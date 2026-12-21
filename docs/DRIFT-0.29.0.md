# DRIFT 0.29.0: blue bubbles, and the dash rule in the identity

Two orders from David on the morning of 2026-12-21,
both from screenshots of his first real AlphaSi chat
through his own server door.

The first: "I see em dashes and I can't tell who is
talking I can't tell if it's me or him my conversation
should be maybe highlighted in blue or something."
His messages sat in a dark grey bubble the same color
family as the screen, and the replies were plain text;
at a glance the two voices blurred together.

The second is his standing law behind the first half
of that sentence: no em dashes, ever, in anything of
his. The replies in those screenshots carried em
dashes (his screenshots show "Either way" and "Look"
each followed by an em dash).

## Fix 1: the user's bubbles are blue

ChatLog is the single message renderer: it is created
once in MainActivity and serves both the Chat and
Code surfaces, and every user message flows through
its one bubble path. The change is in that path only:

- The user bubble fill is now UiTheme.COLOR_USER_BUBBLE,
  0xFF2563EB. The named value already sat in UiTheme,
  defined and unused; the bubble code filled with
  COLOR_SURFACE under a comment saying the accent color
  was reserved for controls, never for the bubble fill.
  That comment is replaced with the order that changed
  it.
- The user bubble text is UiTheme.COLOR_ON_ACCENT,
  pure white, readable on the blue.
- restoreBubble in the find-in-chat path restores
  COLOR_USER_BUBBLE for user bubbles, so clearing a
  search highlight brings the blue back instead of
  painting the old grey.

Nothing else moved: assistant replies keep their
plain full width text under the ALPHAAIDE label, the
meta row is unchanged, the attachment chips under a
user message keep the surface color (they are a
separate row, not the bubble), and the find highlight
still paints its warning color temporarily.

## Fix 2: the dash rule in the standing identity

The rule went into the standing identity prompt the
context assembly charges for every chat, the
agent_identity_core setting in pa-config, as one
sentence appended to the core:

"Never use em dashes or double hyphens; use commas,
periods, or colons instead."

This is a prompt rule only. There is deliberately no
filter on model output: rewriting reply text on
display would mangle code blocks and quoted text,
which are exactly the places a dash can be data
rather than style. The model is told the rule up
front, in the block it reads before the first word.

The numbers, by the house estimate (chars divided by
4, rounding up):

- Identity core: 356 chars and 89 tokens before,
  435 chars and 109 tokens now. The settings test
  that pins the core text and its estimate moved
  with it, and the under-400 cap assertion stands.
- Assembled identity (the core with the armor line
  stapled on, which is what the assembly charges):
  170 tokens before, 190 now. The local identity cap
  is 400, unchanged, so the part still loads in full
  with no refusal and no shedding.
- Chat mode standing load with the environment and
  skills index at their local caps and the identity
  at its real size: 395 before, 415 now. The plan's
  at-cap gate figure of 625 (identity charged at its
  full 400 cap) does not move, because no cap moved.

One delivery detail mattered: an installed app saves
its full settings set to settings.json whenever a
settings backed toggle changes, so a phone that has
been used carries the OLD identity core in that file
and would have kept serving it. The config loader
now upgrades a stored core that still equals the
pre-0.29.0 default text exactly, replacing it with
the current default on load. A core the user edited
themselves does not match and is left alone. Two new
store tests pin both directions.

## Proof

Fix 1, on the ubuntu-server emulator (AVD harness),
capture 171 in app-captures/captures/, PNG plus XML:

- 171-blue-bubbles.png: the shipped 0.29.0 build
  (installed over the top, versionName 0.29.0 and
  versionCode 37 read back from the package manager)
  rendering a stored thread that already held two
  exchanges. Both user messages sit in blue bubbles
  on the right with white text; both replies are
  plain text under the ALPHAAIDE label. A pixel
  sample inside the bubbles reads #2563EB, the named
  fill. The coordinator viewed the capture directly.
  No seeding and no new sends: the change under test
  is the render, and a restored thread exercises the
  same bubble path a live send does.

Fix 2, the assembled prompt itself: the new session
test default_identity_core_loads_190_tokens_with_no_
identity_refusal begins a run on default settings
with an empty begin identity, and reads the assembly
record on the emitted call_model action: the record
is ok, the identity part loaded exactly 190 tokens,
and no refusal names the identity part. The settings
tests pin the core text itself, sentence included.

## Gates

- 983 workspace tests pass, 0 failed (980 at 0.28.0,
  plus the two store tests and the one session proof
  test added here).
- cargo clippy and cargo fmt clean (the pre-existing
  per crate manifest lints warning is unchanged and
  is not a code warning).
- readelf sweep of every .so in the finished APK:
  six libraries (libggml-base, libggml-cpu, libggml,
  libllama, libmtmd, libphoneagent); NEEDED entries
  are sibling libraries or Android system libraries
  (libc, libm, libdl) only.
- Signer is the AlphaAide key, certificate SHA-256
  begins 175b1863.
- No-secret grep over the tree: the only hits are
  the pre-existing fake fixtures in the GitLab
  connector's own tests (glpat-test-token and
  friends), untouched by this release, the same
  state as 0.26.0.
- APK 104,568,726 bytes, 288,874 bytes under the
  feed limit, the same byte count as the three
  releases before it.

## Honest gaps

- The dash rule is guidance to the model, not a
  guarantee. A model can still slip an em dash into
  a reply; the release makes the rule part of its
  standing instructions and accepts that, rather
  than rewriting its words after the fact.
- Replies written before this build keep the marks
  they already have. The stored replies in capture
  171 show em dashes from the old build; nothing
  rewrites history, only new replies get the rule.
- The settings upgrade fires only when the stored
  core matches the old default word for word. A
  phone whose identity core was hand edited keeps
  its own text and does not gain the sentence from
  the default; that is the intended respect for a
  user's own edit, and David's phone carries the
  untouched default, so his upgrades on load.
- Both proofs are emulator side. The closing proof
  is David's phone: his next chat showing blue
  bubbles, and his next AlphaSi replies arriving
  without em dashes.
