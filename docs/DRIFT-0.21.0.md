# Drift ledger: v0.21.0, Phase 8 part one (perception and read-only hands)

This release is the first half of Phase 8, split at the
plan's own ship point (step 3). Steps 1 to 3 shipped:
perception, masking built before any consumer, and
read-only hands. Steps 4 to 6 (action executors, virtual
display over Shizuku, battery and heat guards with the
emergency stop and watchdog) are 0.22.0. Step 7, the
supervised on-phone proof, is David's, on his phone, with
Lulu present in the room; it has not happened and nothing
in this file claims it has.

## What shipped

### Perception (core/09-perception, new real crate)

- The accessibility tree becomes a compact screen summary
  through filters with their own named config
  (perception_summary_token_cap 600, perception_max_nodes
  400, perception_max_depth 12, perception_capture_keep
  20, all in core/01-config). The model never sees the raw
  tree. Filters prune invisible and empty nodes, collapse
  single-child chains, and cap the node count in screen
  order; password node text is blanked at the Java walk
  and never rendered by the summary.
- The shell half: PerceptionService (accessibility
  service), PerceptionTools over the existing ToolHost
  protocol, and the Eyes and screen reading settings
  screen (PerceptionActivity) with the master switch, one
  toggle per tool, the read-only cap lines, the screen
  grant card, and test rows that run the exact path the
  tools use.

### Masking first (plan step 2)

- Masking was built before any surface consumed
  perception. Every window is judged through the
  approvals TierBook twice: the Java service pre-blanks a
  window whose package the core flags (it emits a masked
  marker and never walks the tree), and the Rust summary
  re-judges every window before reading a single node. A
  masked window renders exactly one placeholder line
  naming only the kind of app, never the package, never
  any text. This covers foreground, split-screen,
  picture-in-picture, recents, and the notification shade
  as window surfaces.
- Screen captures are judged the same way: the registry
  probes the foreground package first, the capture judge
  runs, and on a BLOCKED verdict the host capture is
  never called at all (proven by a call-counter fake host
  in the crate tests).
- A screenshot leaving the module asks approvals first:
  screen_capture is class Sensitive and maps to the new
  non-waivable ScreenshotAsk in pa-approvals. It asks at
  every rung including Full access, takes no standing
  answer, and never auto-continues. Adding that member is
  a plan change; plan Phase 8 step 2 is the sanction, and
  the variant's doc comment says so.

### Read-only hands (plan step 3, the ship point)

- Three tools, one family (perception): current_app and
  screen_summary (phone_read), screen_capture
  (sensitive). They ride the agent loop behind the landed
  Phase 7 fence, load only when a run carries the family
  (keyword or Pal driven, charged against
  perception_family_token_estimate 900), and no action
  tools are registered anywhere in this release.

### The self-screenshot slice (David's ask, 2026-12-20)

- The app screenshots its own screens with no permission
  (PixelCopy on its own window), saved under
  files/captures with the keep count enforced. A capture
  outcome ends with the marker line "Capture file: name",
  which is the seam a run's verification card reads; the
  settings test row shows a self-capture inline today.
- Other apps' screens need the per-session
  MediaProjection grant (system consent screen, grant
  held in memory only, foreground capture service). A
  frame whose sampled pixels are all exactly black is
  reported as secure and unseen in plain words, never
  pretended at. Named honest limit: a genuinely
  pitch-black screen reads the same way; the sample
  cannot tell the two apart.

## Carried items from 0.20.0

- A. Markdown bold: LANDED. ReplySegments parses
  same-line **bold** into a BOLD segment and ChatLog
  renders it with a bold style span; inline code and code
  blocks are untouched. Proven live in the emulator:
  capture 115 shows a Kilo reply with bold lead-ins and
  no literal asterisks.
- B. Per-chat model truth on restore: LANDED in code.
  MainActivity now resolves the thread's own ModelScope
  entry before the runner is built and the thread is
  rendered, and PlusSheet resolves its attach rows
  through the open thread instead of global state alone.
  The emulator capture sequence for this (reopen a thread
  carrying the omni per-chat pick from the drawer and
  show the plus sheet rows live) was NOT captured in this
  window; the fix rests on the code path and the compile
  gate, and the capture stays owed. Named here, not
  papered over.
- C. multimodal_enabled switch: LANDED and proven.
  Core gains the nativeSetMultimodalEnabled writer,
  ModelsProvidersActivity gains the Photos and audio
  switch, and MediaConfig.refresh clears the cached
  config on a saved flip. Capture 114 shows the switch
  off after a live flip (it persisted, no revert), and it
  was flipped back on in the same session.
- D. Agent runs feed the hero emblem: LANDED. A clean
  run-level seam existed after all: GenerationState goes
  WORKING in AgentRunner.start and IDLE in
  endSessionOnce, which every settle path calls exactly
  once. No per-step wiring, so the emblem cannot flap
  mid-run.

## Judgment calls and simplifications, named

- The three perception tool toggles and the master
  switch default ON, a deliberate deviation from
  get_location's default-off. Reason: the plan's step 2
  design makes the non-waivable ask the gate for the one
  sensitive tool, the two read tools pass the ladder like
  every read tool, and David explicitly asked for this
  capability. The switches are all on the settings
  screen, one tap from off.
- Surface mapping is deliberately unprecise where the
  platform is: a systemui window cannot be told apart
  from the shade reliably through the accessibility API,
  so systemui windows read as shade (recents is not
  emitted as its own surface); picture-in-picture uses
  the platform's own flag where it exists and otherwise
  folds into split or other; split is decided by window
  bounds against the display. Each choice is commented
  at its site.
- The snapshot wire model carries one field beyond the
  original sketch: a label on the root node, so the
  summary's first line can name the app the way the host
  labeled it.
- A capture wait bound (5000 ms) lives as a named code
  constant in the shell's PerceptionTools, not in
  config: the perception config carries no capture
  timeout and the bound is an Android wait limit only.
- The verification-card thumbnail: the capture marker
  line rides the run record's result text today, and the
  settings test row renders a self-capture inline. A
  thumbnail rendered inside the run's tool card itself
  was not built in this release; the seam is the marker
  contract, and the card rendering is named future work,
  not silently implied.

## Proof, and what is not proven

- Workspace gates: 754 tests green (52 new over 0.20.0),
  clippy clean with -D warnings, fmt clean, no-secret
  grep clean, readelf sweep over every .so in the
  finished APK clean (only sibling and system libraries).
- Emulator captures 110 to 116, viewed by Lulu:
  PerceptionActivity with the service off (110) and on
  (111, enabled through adb settings), the test-row
  summary of a real screen through the tool path (112,
  including an "Also visible (shade)" window), the test
  self-screenshot shown inline (113), the multimodal
  toggle (114), the bold reply (115).
- NOT proven: a live agent run calling a perception tool
  end to end. Capture 116 is the attempt, recorded
  honestly: the free Kilo model answered both the plain
  chat ask and the plan-mode ask from its own knowledge
  without calling the tool. The pipeline the run would
  use is the same ToolHost path the test rows prove, and
  the family registration, fence, and ask behavior are
  covered by the crate tests. The live call still owes a
  model that reaches for the tool, or David's supervised
  session.
- NOT proven: masking against a real BLOCKED app on
  screen (no banking app exists on the emulator). The
  judge order and the never-called capture are proven by
  the crate tests with a fake host; the on-device masked
  capture is part of David's supervised proof.
- Standing gap, unchanged: the supervised on-phone proof
  (plan step 7) is David's, on his phone, with Lulu
  present. Nothing since 0.10.0 is device-verified except
  what David has installed and used himself.
