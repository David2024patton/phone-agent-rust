# DRIFT 0.36.27: The Pro editor build-out, Examples and
Thinking habits, paste, upload, and live counts

## What was ordered

Phase 22 addendum one specced the editor input item:
a Paste button, an Upload file button, and a live
token count beside the maximum on the Pal editor's
long-text sections. Phase 22 addendum three added
two new stored sections to the Pro's makeup,
Examples and Thinking habits, and extended the
same affordances to both. David ordered the
parallel wave on 2026-12-25; this lane built the
two items together as one editor release.

## What was built

### The two new sections on the record

core/15-pals `pal.rs` gains two fields on the Pal
record, riding the JSON wire as `examples` and
`thinkingHabits`, the way persona rides:

- `examples`, capped at MAX_EXAMPLES_CHARS, 16,000
  characters: worked examples that show the Pal
  what good work in its specialty looks like.
- `thinking_habits`, capped at
  MAX_THINKING_HABITS_CHARS, 2,000 characters: how
  the Pal reasons, in plain words.

Both caps are enforced in Pal::validate with the
existing plain words refusal shape ("has examples
longer than 16000 characters, so it was
rejected"). Both default empty in from_json, so
every record written before this release loads
unchanged; a core test pins the at-cap pass, the
one-over refusals, and the old-record load. The
Java holder in Pals.java carries both fields
through parse, write, and the duplicate fallback.

### Prompt assembly order

prompt.rs `prompt_block` is the one assembly, and
the stated order is now: the name and description
header, Agent instructions (the system prompt),
Voice and personality (the persona), Thinking
habits, Examples of good work, then the standing
guard line, the knowledge sources, the selected
skills, and the history line, exactly where those
already stood. Habits and examples each ride only
when non-empty. A core test pins the order and
the empty-section absence. Neither section touches
the NG10 ladder seam: the ladder still resolves
how much the Pal thinks at the thinking seam, and
the habits are text in the prompt, how it thinks.
The plain-chat road and the agent road both build
the Pal block through this one function, so both
carry the new sections.

### The estimator seam

One thin JNI export, Core.nativeEstimateTokens,
implemented in app-core core_jni.rs over
pa_agent_loop::estimate_tokens (characters divided
by 4, rounding up), the same estimator the context
budgeting code runs on. The editor's count lines
are its first shell caller. The seam is a gauge:
the character caps stay the enforcing limit, and
no token cap was added anywhere.

### The editor

PalEditActivity gains the two sections in the
Basics group: Examples directly after
Instructions, Thinking habits directly after
Persona. The full Basics order is now Name,
Description, Instructions, Examples, Persona,
Thinking habits, Starters.

Every long-text section (Description,
Instructions, Examples, Persona, Thinking habits,
Starters) carries the same three affordances,
built once in addSectionTools:

- Paste: fills the section from the clipboard. An
  empty or non-text clipboard answers a plain
  "Nothing to paste" popup.
- Upload file: the system document picker
  (ACTION_OPEN_DOCUMENT, the knowledge import's
  road), read back through the same
  readPickedBytes helper the knowledge PDF and
  photo imports use, under a byte bound of four
  bytes per allowed character plus slack, decoded
  as UTF-8 with a leading BOM stripped. A file
  counts as text when its mime is text/* or its
  name ends .txt, .md, .text, or .markdown, and a
  NUL byte in the decoded text marks it not text;
  either failure refuses in a plain popup and the
  section keeps what it held.
- A live count line under the buttons: characters
  against the section cap and the token estimate
  beside it, labeled "(estimate)" in words,
  updated on every edit through a TextWatcher.
  Characters are Unicode code points, the count
  the core's caps use; the editor's older save
  checks still count UTF-16 units, which can only
  refuse earlier, never later, so the two counts
  never let an over-cap section through.

The refusal choice, stated plainly: fills are
REFUSED, never clamped. A paste or upload that
would put a section over its cap answers a plain
popup naming the section, its limit, and the
incoming size, and the section keeps what it
held. That is addendum one's rule, and it is also
what the proof drives below show. Typing is never
blocked mid-word; the count shows the approach
and save() stays the backstop, with two new save
checks in the existing shape for the new sections
(16,000 and 2,000). The Starters cap is composite
(four starters of at most 200 characters each),
so its count line shows the bare character count
and its fill check mirrors the save shape: more
than four non-empty lines, or any line over 200
characters, refuses the same way.

Built-in Pals open read-only as before; the new
inputs and every section button disable with the
rest of the form.

## What this release is not

- The creation skill and its examples forcing rule
  are NOT here. No creation skill exists yet; this
  lane built the sections the rule will bind, per
  the lane order.
- The Pros rename is NOT here. Lane 0.36.26 owns
  the visible Pal-to-Pro strings; this lane kept
  its changes structural (new sections, buttons,
  seams) so the rebase against that lane is
  text-level only.
- The per-Pro skill access field from addendum
  one is a separate item and is not in this
  release.
- The count line's token figure is an estimate by
  design, labeled as one. It is the harness's own
  estimator, not a model tokenizer.

## Gates

All run on the branch in its own worktree with a
private CARGO_TARGET_DIR:

- cargo test --workspace: 1,335 passed, 0 failed
  (98 suites; the 0.36.22 baseline was 1,323).
  pa-pals carries 53, including the three new
  ones: the at-cap pass and old-record load, the
  one-over refusals for both new sections, and
  the prompt order pin.
- cargo clippy --workspace --all-targets: clean,
  exit 0.
- cargo fmt: applied; only this lane's three Rust
  files moved (pal.rs, prompt.rs, core_jni.rs).
- cargo check -p pa-android-core: clean.
- javac gate over the shell: 356 classes, 0
  errors (348 before this release).
- Server release build: APK 134,436,914 bytes,
  versionCode 71, sha256
  ed1dc03f80da2cb72390b43dc32ecdd0724ff107bd245a981501b7f364ff7bfd,
  signer certificate SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  the permanent key. Readelf sweep of every .so:
  six libraries, NEEDED entries only siblings or
  Android system libraries, and the new
  nativeEstimateTokens export is present in
  libphoneagent.so.

## Proof

Driven on the lane's own emulator instance,
harness27 (a distinctly named clone on
ubuntu-server, port 5570), after dumpsys verified
versionCode 71, versionName 0.36.27 installed over
the clone's 0.36.22. Captures live in
app-captures/captures, numbers 540 to 549.

- 540: the app home on 0.36.27, cold start clean.
- 541: a new Pal's editor, top of Basics:
  Description and Instructions each carry Paste,
  Upload file, and a count line; the new Examples
  section sits directly after Instructions with
  its own buttons.
- 542: Instructions typed with the sentence
  "Always answer from the worked examples first."
  The live count reads 45 of 8,000 characters,
  about 12 tokens (estimate).
- 543: that sentence copied in the editor and
  pasted into Description through its Paste
  button. The Description count moved from 0 to
  45 of 240 characters, about 12 tokens
  (estimate), and the field holds the sentence.
- 544: examples.txt (390 characters) picked into
  Examples through Upload file. The section holds
  the full file text and the count reads 390 of
  16,000 characters, about 98 tokens (estimate).
- 545: big-examples.txt (18,980 characters) picked
  into the same Examples section. The plain popup
  refuses: "That text is too long. The examples
  can hold at most 16,000 characters. This text
  has 18,980. The section keeps what it held."
  After OK, the section still reads 390 of 16,000.
- 546: nul.txt (a file carrying a NUL byte)
  picked into Examples. The plain popup refuses:
  "That file cannot be used here. This section
  takes a text file, and nul.txt does not read as
  text. The section keeps what it held."
- 547 and 548: the Pal saved (the list reads
  Yours: 1 of 24, the Pal named Greeter27) and
  reopened through its Menu, Edit. Examples still
  holds the uploaded text at 390 of 16,000, and
  Thinking habits, typed before the save, still
  holds "Check the worked examples first. Show
  the code you used. Ask before guessing." at 77
  of 2,000 characters. Both new sections persist.
- 549: the chat proof. Greeter27's Brain was set
  to a stub door (a scripted OpenAI-shaped server
  on the build host, reached through adb reverse)
  serving one model, stub/file-model, and the Pal
  was made active and started. Asked "What is the
  example code for this Pro?", the answer bubble
  reads "The example code is EMBER-9027." The
  stub answers that way only when the code appears
  in the request it received; the code exists
  nowhere but the uploaded Examples text. The
  stub's own request log confirms the wire: the
  one chat completion request's system content
  carries the "Thinking habits" section with the
  typed habits and the "Examples of good work"
  section with EMBER-9027 in it. Both new sections
  ride into the run's instruction stack, on the
  wire, in the stated order.

## Merge-turn addendum (the landing, 2026-12-25)

Rebased twice by the finisher: first onto 41256ae
(the 0.36.25 merge plus its LocalProvider fix),
then onto eab94c2 (the 0.36.26 renames merge).
Conflicts were text-level only, in VERSION
(taken as 71 / 0.36.27) and CHANGELOG (this
entry kept on top). PalEditActivity merged
without conflict; the editor's new sections sit
in regions the renames did not touch. One
wording alignment at the merge: this release's
CHANGELOG entry was written before the renames
landed and named the feature "Pal"; the entry
now reads "Pro", matching the visible name the
app ships. Internal names stay Pal everywhere
in code, as the renames release settled.
Combined gates on the final tree are recorded
with the landing in the running note and the
release STATUS entry.
