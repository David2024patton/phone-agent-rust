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

(Filled at landing: cargo test --workspace,
clippy, fmt, javac counts go here.)

## Proof

(Filled at landing: the harness27 emulator drives
go here, capture by capture.)
