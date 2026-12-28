# Drift 06: Chat Run Rendering (captures 31 to 34)

Lane: CHAT RUN RENDERING, AlphaAide v0.10.1 drift hunt.
Analysis only. No code was changed for this report.

## Sources read

Reference spec, in `~/workspace/phone-agent-rust/harness-captures/captures/`:

- `31-run-started.png` and `31-ui.xml`
- `32-run-after-allow.png` and `32-ui.xml`
- `33-run-completed.png` and `33-ui.xml`
- `34-terminal.png` and `34-ui.xml`

Bounds below are raw pixels from the XML dumps, on a 1080 x 2400
capture (density 3.0, so 3 px is about 1 dp). Text in quotes is the
exact `text` or `content-desc` value from the XML unless a PNG is
named as the source.

Our current implementation, read in full for this lane:

- `app-android/src/net/itak/phoneagent/MainActivity.java` (723 lines):
  header, status line, composer, `runnerUi` callbacks, reply meta
  construction in `onReplyDone` and in `renderThread`.
- `app-android/src/net/itak/phoneagent/ChatLog.java` (229 lines):
  bubble rendering in `bubble()`, the meta row in `addMeta()`.
- Supporting slot code read because the terminal and later phase
  shapes live there today: `SlotActivity.java`, `SlotNote.java`,
  `QuickMenu.java` (the Terminal row), and `UiTheme.java` (colors,
  sizes, pill and card shapes).

Repo rules in `docs/RULES.md` were read first.

## Classification key (used on every entry)

- (a) Real rendering change to live chat: the drift is in something
  we already render for a real, working chat today, so the fix
  changes live rendering.
- (b) Slot visual language only: the feature belongs to a later
  phase (agent loop Phase 5, tools Phase 6, approvals Phase 7, and
  the run plumbing around them). No behaviour is implied. The fix
  in this pass is only to make the skeleton slot speak the
  reference visual language (shape, labels, layout, button names),
  so the real feature lands in the right shape later.

Headline result: we ship no run rendering at all. There is no
approval card, no Thoughts row, no tool row, no Work summary, no
Verification card, no cache pill, no run status strip, and no
terminal shape anywhere in `MainActivity.java` or `ChatLog.java`.
A text search of `app-android/src/` for `Approve`, `Work summary`,
`Verification`, `Thoughts`, `Cache hit`, `Cache missed`, `Queue`
and `Waiting for` finds none of those strings in chat code. What
we ship for a run today is: one status `TextView` under the header,
one streaming assistant bubble, and one meta row. The entries
below separate that live drift from the slot shape drift.

---

## 1. Approval card: overall shape does not exist in our chat

- Capture: `31-ui.xml`, `32-ui.xml` (also both PNGs).
- Reference shows: a large, full width, light grey rounded card
  sitting in the message flow, not a dialog and not a bottom sheet.
  In 31 it is bounds `[47,768][1033,1304]` (986 x 536 px, about
  329 x 179 dp). In 32 it is `[47,1042][1033,1634]`, taller because
  its preview is taller. Structure, top to bottom:
  1. Header row: a shield glyph inside a pink blob shape at
     `[80,796][203,919]` in 31 (`[84,1074][199,1189]` in 32), then
     the bold title text `Approve this action?` at
     `[226,831][991,884]` in 31 (`[226,1105][991,1158]` in 32).
  2. A one line body naming the action in progress form, left
     aligned under the header (see entry 4).
  3. A white, inset, rounded preview box holding the exact thing
     being approved (see entry 4).
  4. A right aligned button row (see entries 2 and 3).
- We ship: nothing. No approval card view, string, or slot exists
  in `MainActivity.java` or `ChatLog.java`. The nearest things are
  unrelated: `PermissionsSheet` (the composer lock button, a
  permission rung picker), the `Reply details` `AlertDialog` in
  `MainActivity.onDetails`, and the generic `SlotActivity` card
  (badge plus one note paragraph, see entry 19). None of them has
  the shield header, the action body, the preview box, or the
  button row.
- Fix: build the approval slot as an in-flow chat card in this
  exact shape: grey rounded card, shield in a tinted blob at top
  left, bold `Approve this action?` beside it, action line below,
  white inset preview box, right aligned buttons. It replaces the
  card while pending; it is not a modal.
- Class: (b) slot visual language only. Approvals are Phase 7.

## 2. Approval buttons, file write variant: `Deny` / `Always` / `Allow`

- Capture: `31-ui.xml` and `31-run-started.png`. The card is asking
  to create a file.
- Reference shows, exact texts and bounds, left to right:
  - `Deny` at `[372,1173][457,1226]`, clickable container
    `[338,1137][490,1263]`. In the PNG it is plain text only, no
    pill background, dark blue text.
  - `Always` at `[574,1173][690,1226]`, container
    `[511,1137][753,1263]`. In the PNG it is a light lavender pill,
    dark text.
  - `Allow` at `[837,1173][928,1226]`, container
    `[774,1137][991,1263]`. In the PNG it is the one filled pill,
    dark slate blue with white text. It is the primary action and
    the rightmost button.
  So the hierarchy is: text only reject, light pill for the
  persistent grant, filled pill for the one time grant.
- We ship: no buttons with any of these labels anywhere in chat.
  Our button vocabulary in this area is `Close` (details dialog),
  `Download model (2.7 GB)`, and `Choose a model`.
- Fix: the slot card uses exactly `Deny`, `Always`, `Allow` in
  that order and that hierarchy for a file creation approval:
  `Deny` unfilled text, `Always` light pill, `Allow` filled pill.
  Do not substitute `Approve`, `Yes`, or `OK`, and do not make
  `Deny` a filled or red button.
- Class: (b) slot visual language only. Approvals are Phase 7.

## 3. Approval buttons, command variant: `Deny` / `This run` / `Allow`

- Capture: `32-ui.xml` and `32-run-after-allow.png`. The card is
  asking to run a shell command, after the file write in entry 2
  was allowed.
- Reference shows, exact texts and bounds, left to right:
  - `Deny` at `[358,1503][443,1556]`, container
    `[324,1467][476,1593]`, again plain text only.
  - `This run` at `[560,1503][690,1556]`, container
    `[497,1467][753,1593]`, again the light lavender pill.
  - `Allow` at `[837,1503][928,1556]`, container
    `[774,1467][991,1593]`, again the filled pill.
- Difference from entry 2 that matters: the middle button label is
  scope dependent. For a file write it is `Always` (the grant can
  persist). For running a command it is `This run` (the middle
  grant lasts for this run only). The first and third labels do
  not change.
- We ship: nothing; see entry 2.
- Fix: the slot models the middle button as a named scope label,
  not a fixed string: `Always` for the file write shape,
  `This run` for the command shape. Hard coding one middle label
  for both cards is drift even before the feature exists.
- Class: (b) slot visual language only. Approvals are Phase 7.

## 4. Approval card body and preview: diff preview vs command preview

- Capture: `31-ui.xml`, `32-ui.xml`.
- Reference shows two different body plus preview pairings:
  - File write (31): body text `Creating hello.py…` at
    `[89,942][380,985]` (progressive form of the action, with a
    single ellipsis character). Preview box at
    `[89,1011][991,1094]` holds a diff style line: line number
    `1`, a `+` marker, and the code text
    `print("Hello, World!")` at `[333,1031][775,1074]`, shown in
    the PNG on a pale green added-line background.
  - Command (32): body text `Running python hello.py…` at
    `[89,1216][495,1259]`. Preview box at
    `[89,1285][991,1424]` holds only the plain command text
    `python hello.py` at `[137,1333][439,1376]`, in monospace, no
    diff markers, no line number.
- We ship: no body line and no preview box of either kind.
- Fix: two preview shapes in the slot language, chosen by action
  kind: (i) a diff preview for a file change (line number, `+`
  marker, added line tint), (ii) a plain monospace command preview
  for a run. The body line is always the progressive sentence
  (`Creating <file>…`, `Running <command>…`), never a past tense
  summary and never the raw command alone as the body.
- Class: (b) slot visual language only. Tools are Phase 6,
  approvals Phase 7.

## 5. Approval also arrives as a system notification with different words

- Capture: `31-run-started.png` only. This element is in the PNG
  and is not present in `31-ui.xml` (the XML is the app hierarchy;
  the notification shade item sits over it).
- Reference shows: a notification card at the top of the screen
  with a round `AH` avatar, title `Approval needed`, body
  `Create a Python hello world and run it: wri…` (truncated), an
  expand chevron, and three text actions in a row: `Deny`,
  `Approve`, `Always allow`. Note the wording differs from the
  in-chat card in entries 2 and 3: the notification says
  `Approve` where the card says `Allow`, and `Always allow` where
  the file card says `Always`.
- We ship: no approval notification, and no notification wording
  for approvals anywhere in chat code.
- Fix: record both vocabularies in the slot spec, do not unify
  them by accident: in-chat card is `Deny` / `Always` or
  `This run` / `Allow`; notification is `Deny` / `Approve` /
  `Always allow`, title `Approval needed`.
- Class: (b) slot visual language only. Approvals are Phase 7.

## 6. Thoughts row: collapsible, with a duration and token count on the right

- Capture: `31-ui.xml`, `32-ui.xml` (two instances in 32).
- Reference shows: a borderless row in the message flow, bounds
  `[47,437][1033,563]` in 31, made of: a sparkle glyph in a grey
  circle at the left, the text `Thoughts` at
  `[153,477][308,524]`, an expand chevron with `content-desc`
  `Expand` at `[329,479][371,521]`, and a right aligned meta text.
  First instance: `1s · ~148 tokens` at `[814,483][1022,517]`,
  with `content-desc` `1s · ~148 tokens (estimated)`. The tilde
  marks the count as estimated. Second instance in 32:
  `0s · 4 tokens` at `[865,804][1022,838]`, `content-desc`
  `0s · 4 tokens`, with no tilde.
- We ship: no Thoughts row. Thinking is deliberately hidden:
  `MainActivity` shows only the animated status text `Thinking`,
  `Thinking.`, `Thinking..` (see entry 13), and `ChatRunner`
  documents that think text never reaches the chat. Our header
  pill also says `Thinking` (a settings pill), which is a
  different element using the same word.
- Fix: add the Thoughts row shape to the run slot language:
  sparkle icon, `Thoughts`, expand chevron, right aligned
  `<seconds>s · <tokens> tokens`, with `~` before the token count
  (and `(estimated)` in the accessibility text) when the count is
  an estimate, and no tilde when it is exact. Do not reuse the
  header thinking pill shape for it.
- Class: (b) slot visual language only. The agent loop and its
  thinking stream are Phase 5.

## 7. Tool row, file write: language badge, file name, status, `+1` pill, expand

- Capture: `31-ui.xml` (pending state), `32-ui.xml` (done state).
- Reference shows: a light grey rounded row, bounds
  `[47,584][1033,736]`, with:
  - a pencil glyph in a tinted blob at the left,
  - a small blue language tag `PY` at `[205,620][239,659]`,
  - the bold file name `hello.py` at `[255,618][380,661]`,
  - a second line under the name: `Awaiting approval` at
    `[205,664][475,703]` in 31, which becomes `Write` at
    `[205,664][286,703]` in 32 after the allow. In the 32 PNG the
    icon also gains a small green check badge,
  - a right side diff pill: `+` and `1` (accessibility text
    `1 lines added`) in a grey pill at about
    `[792,598][918,724]`, rendered as `+1` in the PNG,
  - an expand chevron at the far right, `content-desc`
    `Expand code preview`, at `[901,597][1027,723]`.
- We ship: no tool row of any kind. A file change in our chat
  today could only appear as plain text inside a reply bubble.
- Fix: slot row shape is: icon blob, language tag plus bold file
  name on line one, status word on line two (`Awaiting approval`
  while pending, the verb `Write` once done), green `+1` diff pill
  and an expand chevron on the right. Status is part of the row,
  not a separate message.
- Class: (b) slot visual language only. Tools are Phase 6.

## 8. Tool row, command run: a plain one line row, no card

- Capture: `32-ui.xml`.
- Reference shows: above the second approval card there is a
  single line row, bounds `[47,895][1033,1021]`: a small terminal
  style glyph at the left, the text `Run python hello.py` at
  `[136,936][452,979]`, and an expand chevron at the far right,
  about `[931,895][1057,1021]`. No grey card background, no second
  line, no diff pill. It is visibly lighter than the file row in
  entry 7.
- We ship: no command row.
- Fix: keep two distinct tool row weights in the slot language:
  the file row is a filled card with two lines and a diff pill;
  the command row is one borderless line, `Run <command>`, with a
  trailing expand chevron. Do not render both as the same card.
- Class: (b) slot visual language only. Tools are Phase 6.

## 9. Work summary line and card

- Capture: `33-ui.xml` and `33-run-completed.png`.
- Reference shows: a light grey rounded card, bounds
  `[47,1113][1033,1318]`, containing:
  - a double check glyph in a light blue circle at
    `[60,1126][186,1252]`,
  - the bold title `Work summary` at `[205,1147][449,1190]`,
  - the subtitle `Worked for 53s` at `[205,1193][434,1232]`
    (past tense, total run duration, not the reply duration),
  - a right side count pill with the text `2 / 2` at
    `[825,1172][882,1206]` inside a pill at about
    `[791,1126][917,1252]` (steps done over steps total),
  - an expand chevron, `content-desc` `Expand activity`, at
    `[901,1126][1027,1252]`,
  - a bottom progress strip: two separate green bars side by
    side under the text, at about `[205,1210][594,1336]` and
    `[602,1210][991,1336]` in the XML view tree, rendered in the
    PNG as two filled green segments, one per completed step.
- We ship: nothing resembling it. The words `Work summary` and
  `Worked for` appear nowhere in the app. Our only duration is
  the meta row seconds value in entry 15.
- Fix: slot card in this shape: check icon, `Work summary` title,
  `Worked for <total>s` subtitle, `<done> / <total>` pill,
  expand chevron, and one green segment per step in a segmented
  bar (segments, not one continuous progress bar).
- Class: (b) slot visual language only. The agent loop is
  Phase 5 and its tools are Phase 6.

## 10. Verification card

- Capture: `33-ui.xml` and `33-run-completed.png`.
- Reference shows: a light grey rounded card directly under the
  Work summary card, bounds `[47,1339][1033,1491]`, containing:
  - a `?` glyph in a grey rounded square at `[60,1352][186,1478]`,
  - one single line of text only: `Verification · Checks not run`
    at `[205,1394][662,1437]`. Title and state are joined by a
    middle dot on the same line. There is no subtitle, no count
    pill, and no progress bar,
  - an expand chevron at the far right, `[901,1352][1027,1478]`.
  The state shown is the honest negative state: checks were not
  run, said in the card title line itself.
- We ship: no Verification card, and no equivalent. Our nearest
  element is the `Reply details` dialog, which is about the model
  and timing, not about checks.
- Fix: slot card in this shape: question mark tile, one line
  `Verification · <state>`, expand chevron. Keep the state in the
  title line (`Checks not run` here) rather than as a subtitle or
  a badge, and keep it visually plainer than the Work summary
  card (no pill, no bar).
- Class: (b) slot visual language only. Verification belongs to
  the run and tool phases (Phases 5 and 6).

## 11. Edited files row in the completed run

- Capture: `33-ui.xml`.
- Reference shows: between the reply text and the Work summary
  card there is a separate light grey row, bounds
  `[47,914][1033,1066]`: a file code glyph in a light blue circle,
  the bold file name `hello.py` at `[205,969][330,1012]`, a right
  side `+1` pill at `[800,928][926,1054]` (text `+1` at
  `[844,969][882,1012]`), and an expand chevron with
  `content-desc` `Expand edited files` at
  `[901,927][1027,1053]`. Unlike the pending tool row in entry 7
  it has no language tag (`PY` is gone) and no status second line.
- We ship: no edited files row.
- Fix: the completed state row is its own shape, not a reuse of
  the pending tool row: file icon, bold name only, `+1` pill,
  `Expand edited files` chevron. Drop the language tag and the
  status line when the run completes.
- Class: (b) slot visual language only. Tools are Phase 6.

## 12. Completed assistant reply: plain full width text with a name label, not a bubble

- Capture: `33-ui.xml` and `33-run-completed.png`.
- Reference shows, top to bottom:
  - a small caps sender label `ANDROIDHARNESS` at
    `[47,458][291,492]`, left aligned, above the reply,
  - the reply as plain full width body text with no bubble
    background and no inset: `Created  hello.py  and ran it — output:`
    at `[47,513][720,563]`, where the file name is an inline code
    chip (in the PNG it is underlined, monospace, on a light chip
    background),
  - a bordered code block card at `[47,600][1033,806]` with a
    small header word `code` at `[79,650][896,687]`, a copy icon
    at the top right with `content-desc` `Copy code`, and the
    output text `Hello, World!` in monospace at
    `[79,731][1001,774]`,
  - a closing plain line `Exit code 0. File:  hello.py ` at
    `[47,843][537,893]`, again with the file name as an inline
    code chip.
- We ship: every assistant reply is a bubble. `ChatLog.bubble()`
  gives it the surface color background, 18 dp radius, 12 dp by
  9 dp padding, left gravity, and a 56 dp right inset
  (`UiTheme.BUBBLE_INSET`). There is no sender label, no inline
  code chip rendering, no code block card, and no copy control
  inside a reply. Streaming text is set as one plain string on
  that one `TextView`.
- Fix: this is live drift, not only run drift. Move live assistant
  rendering to the reference shape: small caps app name label
  above the reply, reply text full width with no bubble fill and
  no 56 dp inset, inline code chips for file names, and a
  bordered code block card with a language header word, a
  top right `Copy code` icon, and monospace content. Keep the
  user bubble shape from entry 20.
- Class: (a) real rendering change to live chat.

## 13. Running status line: a strip above the composer, not a line under the header

- Capture: `31-ui.xml`, `32-ui.xml` (running), `33-ui.xml`
  (completed, strip absent).
- Reference shows: while approval is pending, a status strip sits
  directly above the composer, bounds `[0,2055][1080,2181]`: a
  small `AH` logo mark at the left and the text
  `Waiting for your approval` at `[110,2099][1043,2136]`. It is
  present in both 31 and 32 with that exact text. In 33, after
  completion, the strip is gone entirely; there is no idle status
  text left on screen.
- We ship: a single status `TextView` placed under the header at
  the top of the screen (`MainActivity.onCreate`, added right
  after `buildHeader()`), with `TEXT_SMALL` muted text. Its live
  strings are `Ready. The brain is on this phone now. Say hello.`,
  the animated `Thinking` plus dots, `Answering...`, plus model
  load and download strings. There is no status strip above the
  composer, no `Waiting for your approval` text, and a status line
  is always visible, including when idle.
- Fix: split this in two. For live chat, move the working state
  language to the reference position and shape: a strip directly
  above the composer that exists only while something is running
  or waiting, and nothing when idle, instead of a permanent muted
  line under the header. The run specific text
  `Waiting for your approval` is part of that strip's slot
  vocabulary. The permanent ready sentence should not survive as
  an always on status line.
- Class: (a) real rendering change to live chat for the position,
  persistence, and shape of the status we already show;
  the `Waiting for your approval` wording itself is
  (b) slot visual language only (Phase 5 and Phase 7).

## 14. Composer while running: `Queue message` hint and a red Stop button

- Capture: `31-ui.xml`, `32-ui.xml` (running), `33-ui.xml`
  (completed).
- Reference shows, in 31 and 32: the composer input hint text is
  `Queue message` at `[326,2218][586,2276]` (`content-desc`
  `Message input`), the button at the right end of the composer
  has `content-desc` `Stop` at `[901,2184][1027,2310]` and is a
  filled red circle with a white square glyph in the PNG, and the
  permission button keeps `content-desc`
  `Permission · Confirm risky actions`. Typing during a run
  queues a message instead of sending one.
  In 33, completed: the hint returns to `Message…` at
  `[326,2218][497,2276]` and the right button becomes
  `content-desc` `Send message`, disabled, an up arrow in a pale
  circle in the PNG.
- We ship: the composer hint is always `Message...` (three ASCII
  dots, set once in `buildComposer()`), and the right button is
  always the up arrow send icon. While busy, `refreshSendEnabled()`
  only disables it and sets its alpha to 0.5. There is no Stop
  state, no red state, and no queue hint. The user cannot type a
  queued follow up during a reply, and cannot stop a reply from
  the composer.
- Fix: give the live composer a busy shape in the slot language:
  hint switches to `Queue message`, send button switches to a
  filled red Stop button, and both switch back on completion
  (`Message…` with the ellipsis character, up arrow send). The
  queue and stop behaviours are later phase; the two visual
  states are the fix in this pass.
- Class: (b) slot visual language only for the queue and stop
  states, with one (a) detail inside live rendering: our idle
  hint uses `Message...` and the reference idle hint is
  `Message…`.

## 15. Meta row shape: separator, model line, and the restored thread path

- Capture: `33-ui.xml`.
- Reference shows: one meta row under the Verification card,
  made of three icon only buttons on the left and a right aligned
  two line block:
  - `Copy` button, container `[48,1492][174,1618]`, glyph
    `content-desc` `Copy`,
  - `Read aloud` button, container `[174,1492][300,1618]`,
  - `More response actions` button, container
    `[300,1492][426,1618]`, the horizontal dots glyph,
  - right block line one: `53s · 9:11 PM` at
    `[729,1520][900,1554]` (duration and finish time joined by a
    middle dot, on one line),
  - right block line two: `free` at `[851,1554][900,1588]`,
    right aligned under the time. This is the short model name,
    matching the header model selector text `free`, in lower case.
- We ship (`ChatLog.addMeta`, `MainActivity.onReplyDone` and
  `renderThread`): the same three icon only buttons on the left,
  in the same order (copy from `R.drawable.ic_copy`, speak from
  `R.drawable.ic_speak`, details from `R.drawable.ic_dots_h`),
  each a 44 dp box with a 22 dp muted glyph, and a right aligned
  vertical stack of two 12 sp muted lines. That skeleton matches.
  The drift is in the text and in one code path:
  1. Separator: our live time line is built as
     `secs + "s - " + finish`, for example `53s - 9:11 PM`, with
     a hyphen and spaces. The reference is `53s · 9:11 PM`, with
     a middle dot.
  2. Model line: ours is `selected.title`, the full catalog title
     of the model entry. The reference second line is the short
     selector name, `free`.
  3. Restored threads disagree with live replies: in
     `renderThread` the meta `timeLine` is set to the time only
     (no duration at all), and `modelLine` is again the full
     title, so a reopened thread shows a different meta shape
     from the reply that was just produced live.
  4. Position: our meta row is added directly under the reply
     bubble. In a completed run the reference meta row sits below
     the edited files row, the Work summary card, and the
     Verification card, not directly under the text.
- Fix: in live meta rendering, use the middle dot form
  `<seconds>s · <h:mm a>`, use the short model name on the second
  line, and make `renderThread` build exactly the same two lines
  as `onReplyDone` (duration plus time, short model name) so live
  and restored replies match. Item 4 is run ordering and belongs
  with entries 9 to 11.
- Class: (a) real rendering change to live chat for items 1 to 3.
  Item 4 is (b) slot visual language only.

## 16. Second meta row: speed pill on the left, cache pill on the right

- Capture: `33-ui.xml`.
- Reference shows: a second row under the meta row in entry 15,
  made of two pills:
  - left pill at `[73,1607][224,1733]` with a lightning glyph and
    the text `122 tk/s` at `[120,1653][224,1687]`,
  - right pill, container `[599,1607][1033,1733]`, with a check
    glyph in a green arc (`content-desc` `Cache hit`), the text
    `Cache hit · 30.07%` at `[684,1652][943,1689]`, and a chevron
    at the right with `content-desc` `Show cache details`.
- We ship: no second row, no speed pill, and no cache pill.
  `ChatLog.addMeta` adds exactly one row. Our details text
  actively says the opposite of a speed reading:
  `Tokens used are not reported by the local engine.`, and
  `QuickMenu` repeats that in `Context & limits`.
- Fix: add the two pill shapes to the meta slot language (light
  grey pill, glyph plus value on the left; cache pill with status
  icon, `Cache hit · <percent>%`, and a details chevron on the
  right), but do not invent values: until the engine reports a
  real speed and a real cache figure, the pills stay part of the
  slot shape only and no number is rendered for a live reply.
- Class: (b) slot visual language only. The data does not exist
  in the current engine path; the shape is the drift.

## 17. Cache pill while running: `Cache missed` over `last completed`

- Capture: `31-ui.xml`, `32-ui.xml`.
- Reference shows: during the run, a different cache element
  floats right aligned above the Tip card (entry 18), container
  `[475,1784][1048,1910]`: a circled cross glyph with
  `content-desc` `Cache missed`, the bold text `Cache missed` at
  `[560,1829][756,1866]`, the lighter text `last completed` at
  `[772,1830][958,1864]` on the same line, and a chevron with
  `content-desc` `Show cache details` at the right. In the PNG
  the pill ground is pale red. Note the spelling: the running
  pill says `Cache missed`, the completed pill in entry 16 says
  `Cache hit · 30.07%`.
- We ship: no cache element in any state.
- Fix: the running cache pill is a separate slot shape from the
  completed one: pale red pill, cross icon, bold `Cache missed`,
  muted `last completed`, details chevron. Do not reuse the
  completed `Cache hit` pill for the running state.
- Class: (b) slot visual language only.

## 18. Tip card while the agent works: the `/btw` card

- Capture: `31-ui.xml`, `32-ui.xml`. Absent in 33.
- Reference shows: a bordered, rounded card above the status
  strip, bounds `[32,1910][1048,2067]`, with a lightbulb glyph in
  a pink blob at the left, a small label `Tip` at
  `[164,1931][204,1965]`, the body text
  `Quick question while the agent works? Type /btw and your question. It sees everything so far and never joins the chat.`
  at `[164,1965][906,2046]` (the PNG truncates the last line, the
  XML carries the full sentence), and a dismiss control at the
  right with `content-desc` `Dismiss tip`, container
  `[923,1927][1049,2053]`.
- We ship: no tip card, no `/btw` affordance, and nothing in that
  screen position.
- Fix: slot card in this shape for the running state only:
  bulb icon, `Tip` label, the `/btw` body sentence above, and a
  dismiss control. It is dismissed or absent once the run
  completes.
- Class: (b) slot visual language only. The agent loop is
  Phase 5.

## 19. Terminal screen (34): our slot is a generic note card, not a terminal shape

- Capture: `34-ui.xml` and `34-terminal.png`.
- Reference shows a full screen terminal with four parts:
  1. Header, bounds `[0,128][1080,289]`: a back arrow button
     (`content-desc` `Back`) at `[12,145][138,271]`, the title
     `Terminal` at `[158,163][324,216]`, and a subtitle under it,
     exact text
     `bash, app user, /storage/emulated/0/Android/data/com.androidharness.app/files/workspace`
     at `[158,216][660,252]` (the PNG truncates it with an
     ellipsis). Three header actions on the right: a toggle with
     `content-desc` `Command mode`, checked, at
     `[682,145][808,271]`; a button with `content-desc`
     `Show keyboard` at `[808,145][934,271]`; a button with
     `content-desc` `More terminal actions` at
     `[934,145][1060,271]`.
  2. Terminal surface: one large white rounded view, bounds
     `[32,311][1048,2052]`, `content-desc`
     `Terminal screen. Tap to type.`, focused. In the PNG it shows
     the prompt as teal monospace text, the working directory
     path followed by ` $ ` and a solid block cursor, and nothing
     else.
  3. Accessory key bar, two rows, bounds
     `[0,2074][1080,2337]`. Row one, exact texts in order:
     `Esc`, `Ctrl`, `Alt`, `Tab`, `Home`, up arrow
     (`content-desc` `Up arrow`), `End`, `PgUp`. Row two:
     `Fn`, `^C` (`content-desc` `Ctrl+C, interrupt`), `/`, `-`,
     left arrow, down arrow, right arrow, `PgDn`. `Ctrl`, `Alt`,
     and `Fn` are toggle keys (checkable, with a `CheckBox` in the
     hierarchy). In the PNG `Ctrl`, `Alt`, and `Fn` sit on light
     blue pills and `^C` on a pink pill; the rest are light grey.
  4. No chat composer, no message list, no bottom navigation.
- We ship: the only Terminal entry point is the `Terminal` row in
  `QuickMenu`, which opens the generic `SlotActivity` with the
  title `Terminal`, the phase `Phase 6`, and the body
  `A terminal for the workspace arrives with tools in Phase 6.`
  `SlotActivity` renders: a `<` text glyph as the back control
  (not an arrow icon button), the title in 20 sp bold, and one
  `SlotNote` card holding a badge `Arrives with Phase 6` above
  that one sentence. There is no subtitle, no shell or path line,
  no header actions, no terminal surface, no prompt, no cursor,
  and no accessory key bar.
- Fix: give the Terminal slot the reference skeleton shape: back
  arrow plus `Terminal` title plus a
  `bash, app user, <workspace path>` subtitle, the three header
  actions (`Command mode` toggle, `Show keyboard`,
  `More terminal actions`), one large rounded terminal surface
  with a prompt line and block cursor and the
  `Terminal screen. Tap to type.` accessibility text, and the two
  accessory rows with the exact key labels and order above, with
  `Ctrl`, `Alt`, and `Fn` as toggles. The shell itself stays
  Phase 6; the shape is the fix in this pass. Keep the honest
  phase note available, but not as the whole screen.
- Class: (b) slot visual language only. Tools and the terminal
  are Phase 6.

## 20. User bubble colour: reference is a neutral grey bubble, ours is the accent colour

- Capture: `31-ui.xml`, `32-ui.xml`, `33-ui.xml` (same in all
  three), and all three PNGs.
- Reference shows: the user message `Create a Python hello world and run it`
  in a right aligned bubble, container `[354,305][1033,431]`,
  text at `[393,346][994,389]`. In the PNGs the bubble fill is
  light neutral grey and the text is dark. It is the same grey
  family as the tool and summary cards, not a brand colour.
- We ship: `ChatLog.bubble(true)` uses
  `UiTheme.COLOR_USER_BUBBLE` (`0xFF2563EB`, the blue accent) as
  the fill and `COLOR_ON_ACCENT` (white) as the text colour, with
  the same 18 dp radius. User and brand accent are the same
  colour in our chat.
- Fix: render the live user bubble on the neutral surface grey
  with dark text, matching the reference, and reserve the accent
  colour for controls (send button, pills, links). This also
  affects the lock button's full access state, which reuses
  `COLOR_USER_BUBBLE` in `MainActivity.refreshLockBtn`.
- Class: (a) real rendering change to live chat.

---

## Summary table

| # | Item | Class |
|---|------|-------|
| 1 | Approval card overall shape missing | (b) |
| 2 | Approval buttons, file write: `Deny` / `Always` / `Allow` | (b) |
| 3 | Approval buttons, command: `Deny` / `This run` / `Allow` | (b) |
| 4 | Approval body and preview: diff vs command | (b) |
| 5 | Approval notification wording: `Approval needed`, `Approve`, `Always allow` | (b) |
| 6 | Thoughts row with duration and token count | (b) |
| 7 | Tool row, file write, with `+1` pill and status line | (b) |
| 8 | Tool row, command run, one borderless line | (b) |
| 9 | Work summary card, `Worked for 53s`, `2 / 2`, segmented bar | (b) |
| 10 | Verification card, `Verification · Checks not run` | (b) |
| 11 | Edited files row in the completed run | (b) |
| 12 | Completed reply: label, plain text, code chips, code block | (a) |
| 13 | Running status strip above the composer | (a) position and shape, (b) run wording |
| 14 | Composer while running: `Queue message`, red Stop | (b), plus (a) for the `Message…` ellipsis |
| 15 | Meta row: middle dot separator, short model name, restored thread parity | (a) |
| 16 | Second meta row: `122 tk/s` pill and `Cache hit · 30.07%` pill | (b) |
| 17 | Running cache pill: `Cache missed`, `last completed` | (b) |
| 18 | Tip card with the `/btw` sentence | (b) |
| 19 | Terminal screen slot shape (capture 34) | (b) |
| 20 | User bubble: neutral grey, not accent blue | (a) |

Total: 20 entries. Class (a), real live chat rendering: entries
12, 13 (in part), 14 (in part), 15, and 20. Everything else is
(b), slot visual language only for Phases 5, 6, and 7, with no
behaviour implied.

## Notes on method and limits

- Every reference string above was taken from the XML `text` or
  `content-desc` attributes, not read off the PNGs, except entry
  5 (the notification, which is only in `31-run-started.png`) and
  colour and fill observations, which are PNG only because the
  XML dumps carry no colour data.
- Colours for our side are the named constants in `UiTheme.java`.
  Colours for the reference side are described in plain words
  from the PNGs, because the captures carry no hex values.
- Nothing in this lane was verified on a device. This is a
  code to capture comparison only.
