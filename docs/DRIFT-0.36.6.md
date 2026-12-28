# DRIFT 0.36.6: output rules, enforced by the harness (Phase 17)

David's ruling of 2026-12-22: the dash rule stops being
advice to the model and becomes behavior of the harness
itself, reversing the guidance-only design of 0.29.0. The
identity core keeps carrying the sentence; this build is
the guarantee behind it. The same cycle also moves the
signing keystore password out of the tracked files, at
David's order ("Move it out, no rotation"), answering the
law audit's security finding.

## The output rules module

New crate core/26-output-rules (pa-output-rules), one job:
a pure text transform over completed assistant prose.
Zero dependencies, a hand scanner, no model tokens, no
repair loop. Settings in 01-config, both default on:
output_rules_enabled (the master switch) and
output_rule_no_em_dash (rule one). The JNI seam is
Core.nativeFilterAssistantText, which reads the live
settings and fails open to the input unchanged, so a
filter fault can never lose a reply.

The transform, as implemented and pinned by its tests:

- A dash unit is a run of the em dash character (any run
  length counts as one unit) or exactly two hyphens.
  Runs of three or more hyphens are markdown structure
  and pass through. Single hyphens, hyphenated words,
  ranges, negative numbers, and the minus sign are never
  touched.
- A clause dash, spaced or unspaced, becomes a comma
  and a space, consuming the spaces around it so no
  double space or space before a comma survives. A
  colon is never invented: comma is the deterministic
  choice, recorded here because colon intent is not
  mechanically decidable.
- A dash ending a paragraph or the text becomes a
  period, unless the character before it is already
  terminal punctuation. Paragraph breaks are preserved.
- Protected, byte-identical, always: fenced code blocks
  (backtick and tilde fences; an unclosed fence protects
  to the end of the text), inline code spans, markdown
  link targets, bare http and https URLs, and file path
  tokens in prose.
- Either switch off returns the input byte for byte.

Two examples from the crate's own tests:

- "Explored the workspace — found 3 files — and
  summarized them -- all done" becomes "Explored the
  workspace, found 3 files, and summarized them, all
  done".
- "He paused —" at a paragraph end becomes "He paused."

## The seams

- Chat: ChatRunner filters the completed reply at
  onDone, before the store write, so the stored text is
  the filtered text and every later surface (render,
  copy, speech) reads the same words. Streamed pieces
  are never filtered; the transform runs whole, at
  completion, per the spec.
- Runs: AgentDriver.settleFinished filters the run's
  final assistant text and its report (the run summary)
  at the one completion point where both are still
  unstored. Tool outputs, file contents, and code are
  not assistant prose and are never passed through the
  filter. RunRender needed no change; it renders no
  assistant prose of its own. One judgment call: the
  record's verification string is core wording, not
  model prose, and is left unfiltered.
- Speech: no code change was needed, and the wiring is
  proven from the code. TtsSpeaker is only ever reached
  through MainActivity.speakReply, and every caller
  passes stored text, which is filtered by the two
  seams above. Speech reads what the screen shows.
- Settings: the Voice & speech screen gains an Output
  rules card with two switches, "Output rules" and
  "No em dashes in replies", plumbed through JNI
  setters in the dictation pattern. That screen is the
  home of the standing-behavior toggles; the general
  Settings screen carries no switches at all.

## The keystore password move

The law audit found the signing keystore password as a
plain literal in tracked files. It lived in exactly two:
app-android/build.sh (four occurrences) and
app-android/SIGNING.md (one). The value now lives in
~/workspace/phone-agent-rust/keystore-password.txt,
outside the repo checkout, permissions 600. build.sh
resolves it at startup and release.sh preflights it;
both stop with a plain message naming the file when it
is missing or empty, and the location can be overridden
with ALPHA83_KEYSTORE_PASSWORD_FILE. No fallback literal
exists anywhere. SIGNING.md now says where the value
lives and how the scripts read it, without the value.
A grep of the tracked tree for the value returns zero
hits. The 0.36.6 release build signed through the new
read path and the signer fingerprint is unchanged
(175b1863), which is the proof the path works.

Honest remainder, recorded at David's decision: the
value still exists in this repo's git history, in the
commits that carried build.sh and SIGNING.md before
this move. David chose no rotation and no history
rewrite on 2026-12-22, so the history stands as it is.
Anyone with the repo's history and the keystore file
could still sign as this app; the move ends the
exposure in the living files, not in the past.

## Proof (emulator, stub door, captures 259 to 263)

The proof build was installed on the rig's emulator
against the stub door, scripted to answer with prose
carrying spaced em dashes, a double hyphen, and a
sentence-ending em dash, plus a fenced sh block whose
comment carries an em dash and whose command carries
--force, plus a bare URL containing a double hyphen.

- 259, Drive 1, filter on: the thread renders the
  prose comma-cleaned and the sentence-ending dash as
  a period; the code card and the URL render exactly
  as scripted. The stored thread text, pulled from the
  device and byte-compared by script, equals the
  expected filtered text byte for byte, and the code
  span inside it is byte-identical to the script. The
  diag log records exactly one line for the send:
  output rules rewrote 4 dash units, the 4 prose units.
- 260: the Voice & speech screen showing the new
  Output rules card, both switches on.
- 261, Drive 2, master switch off: the same scripted
  reply renders with its em dashes and double hyphen
  back, and the stored text equals the raw script byte
  for byte. The pre-phase behavior is the off behavior.
- 262: the speech seam. Tapping the reply's speaker
  icon produced diag lines (tts speaking 2 chunks) and
  logcat shows the system TTS engine synthesizing one
  request per chunk, so the speech path demonstrably
  received the reply's stored text and handed it to
  the engine.
- 263: the master switch restored on.

TTS limits, stated plainly: the rig runs with no
audio, so there is no audible proof, and neither the
diag log nor logcat carries the spoken text itself.
That the spoken words are the filtered words rests on
the seam: speech only ever receives the stored text,
and the stored text is byte-compared filtered in
Drive 1. David's phone is the closing proof, as with
every release.

## Gates

1079 workspace tests passed, 0 failed, run by the
coordinator on the final tree. The new crate carries
13 tests of its own, and pa-config gained the two
settings' store tests. Clippy clean apart
from the pre-existing per-crate manifest lint notes;
fmt clean. Readelf sweep of the shipped APK clean:
six libraries, NEEDED entries are siblings plus libc,
libm, libdl only. Signer SHA-256 begins 175b1863,
unchanged, verified on the feed copy. No-secret grep
over the diff clean. Em dash characters in the diff
appear only inside the new crate's test fixtures,
where they are the input under test; all prose the
crew wrote obeys the rule it ships. APK 103,970,794
bytes, 886,806 under the 104,857,600 limit. Feed
carries 0.36.6 / code 50 with the sha256 field
matching the published APK.
