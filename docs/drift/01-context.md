# Drift 01: Context & limits (lane CONTEXT & LIMITS)

Analysis only, written 2026-12-20 against branch phase1-chat-apk,
HEAD ec2b73b (0.10.0). No code was changed for this file.

Reference spec, read first-hand for this lane:

- `harness-captures/captures/21-context-and-limits.png` (viewed)
- `harness-captures/captures/21-ui.xml` (uiautomator dump, package
  `com.androidharness.app`; every quoted string and bounds box below
  is copied from this dump unless marked as PNG-only)

Our implementation, read first-hand for this lane:

- `app-android/src/net/itak/phoneagent/QuickMenu.java` lines 92 to
  102: the only "Context & limits" surface. It is an
  `AlertDialog.Builder` with title "Context & limits", a three line
  plain text message, and one positive button "Close".
- `app-android/src/net/itak/phoneagent/PlusSheet.java` lines 28 to
  33: a second, different context surface, a non-clickable info row
  titled "Context and Usage".
- `app-android/src/net/itak/phoneagent/MainActivity.java` lines 164
  to 172: a third place context facts appear, inside the per-reply
  "Reply details" text built in `runnerUi.onReplyDone`.
- `app-android/src/net/itak/phoneagent/LocalProvider.java` line 13:
  `CTX_TOKENS = 4096`, passed to `bridge.nativeLoad(modelPath,
  CTX_TOKENS, LOAD_THREADS)` at line 61. This is the real window.
- `core/01-config/src/settings.rs`: `n_ctx` defaults to 4096 and
  `max_tokens` (longest reply) defaults to 1024;
  `Core.nativeMaxTokens()` returns the settings value.
- The bridge exposes no token counts. `LlamaBridge.nativeGenerate`
  takes user text bytes and a max token count and streams text
  pieces back; `ChatEngine.java` only accumulates the reply text
  and a duration. Nothing anywhere in the Java shell counts tokens.

## How the reference gets its numbers (the honesty pattern to copy)

The reference does not claim a provider token count for the
breakdown. The note under the breakdown, exact text from 21-ui.xml:

"Estimated from text length, about 4 characters per token. The
provider's own count can differ a little."

So each breakdown row is that section's text length in characters
divided by about 4, the percent is that estimate divided by the
window, and "Free space" is the window minus the estimates. In the
capture the chat is empty, so every row reads "0" and "0.0%", free
space reads "256K" and "100.0%", and the ring reads "0%".

Our fix must follow the same pattern with our real inputs:

- Window: `LocalProvider.CTX_TOKENS` = 4096 tokens, displayed in
  the reference's compact style as "4K" (the reference renders
  262144 as "256K"). Never copy the reference's "256K": that is
  their provider's window, not ours.
- Messages: total characters of the current thread's message
  texts. The data already exists: `ChatStore.ThreadData.messages`
  (role, text, tsMs), held by `ChatRunner.thread()`.
- Tool definitions: 0 in our build today, and honestly so.
  `ChatRunner.send` passes only the single user text to
  `ChatEngine.execute`, which calls `LocalProvider.generate` with
  that one text. No tool definitions are sent to the model.
- System Prompt: 0 in our build today, for the same reason. No
  system prompt text is passed to the bridge anywhere in the
  shell.
- Meta Context: 0 in our build today. No meta or wrapper context
  is added around the user text before `nativeGenerate`.
- Session Tokens: the reference's cards are session counters
  (see entry 15). Our bridge reports none, so ours must be
  estimates built from text we do hold (cumulative input and
  reply characters divided by 4, labelled as estimates), or
  shown as not reported. They must never be presented as engine
  counts. See entry 16 for the cached tokens card, which has no
  local equivalent at all.

## What already matches (not drift)

- The sheet title text "Context & limits" matches the reference
  title exactly (21-ui.xml, bounds [53,420][490,499]). Ours uses
  the same string as the AlertDialog title in QuickMenu.java
  line 96 and as the QuickMenu row label at line 93.
- The bottom button label "Close" matches (21-ui.xml, bounds
  [492,2206][588,2259]). Ours uses "Close" as the dialog positive
  button label in QuickMenu.java line 101. Placement and shape
  differ; see entry 18.
- Our window number is real: 4096 is the value actually loaded,
  not a display invention.

## Drift entries

### 1. Container: tabbed bottom sheet vs a stock AlertDialog

- Capture: 21-context-and-limits.png and 21-ui.xml.
- Reference: a bottom sheet covering the screen from y=293 down,
  rounded top corners, over a dimmed app. Above it is a clickable
  scrim view with content-desc "Close sheet", bounds
  [0,0][1080,293]. The sheet body below the tabs is a ScrollView,
  bounds [53,657][1027,2127].
- We ship: QuickMenu.java lines 95 to 102 build a stock
  `AlertDialog` with a title, a message, and one button. No sheet,
  no scrim behaviour of our own, no scroll structure, no rounded
  sheet chrome.
- Fix: build the surface as a bottom sheet using the existing
  `SheetUi.bottomSheet` chrome (the same chrome QuickMenu itself
  already uses for its own menu), with a scrolling content area
  and the pinned Close row from entry 18. The AlertDialog goes
  away.

### 2. Drag handle missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: at the top centre of the sheet there is a drag
  handle: a focusable, long-clickable view, bounds
  [477,293][603,420], containing a view with content-desc
  "Drag handle", bounds [498,351][582,362]. In the PNG it is the
  short dark pill above the title.
- We ship: an AlertDialog has no handle. (Our own SheetUi does
  draw one, but this surface does not use SheetUi.)
- Fix: comes free with entry 1 if the sheet is built on
  `SheetUi.bottomSheet`, which already draws the handle pill.

### 3. The four-tab bar is missing entirely

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: directly under the title, four equal tabs in one
  row, each a checkable, clickable view:
  - "Usage", bounds [53,531][292,657], checked=true (selected)
  - "Context", bounds [297,531][537,657], checked=false
  - "Limits", bounds [542,531][782,657], checked=false
  - "Recovery", bounds [787,531][1027,657], checked=false

  In the PNG the selected tab "Usage" is a filled dark blue pill
  with white icon and text; the other three are light grey pills
  with dark text. Each tab carries an icon above its label
  (PNG only, icons have no text or content-desc in the XML):
  Usage shows a circular ring/refresh mark, Context shows a
  pushpin, Limits shows a gauge, Recovery shows a history clock
  with a counter-clockwise arrow.
- We ship: no tabs at all. QuickMenu.java shows all of its
  context information as three lines of dialog text. There is
  also no pushpin or gauge drawable in
  `app-android/res/drawable-xxxhdpi/` (the set has ic_context and
  ic_clock, nothing pin or gauge shaped).
- Fix: build a four-tab segmented row, "Usage", "Context",
  "Limits", "Recovery" in that order, selected tab filled with
  the accent, the rest on the muted surface, one tab selected at
  a time, "Usage" selected on open (the state the capture shows).
  Draw and add the missing pin and gauge icons in the same drawn
  icon set as the existing icons; the Usage ring can reuse the
  ring built for entry 5's style, and ic_clock is the closest
  existing glyph for Recovery.

### 4. Context, Limits, and Recovery tab contents: absent in ours, unverified in the reference

- Capture: 21-ui.xml and 21-context-and-limits.png show the
  "Usage" tab only. The other three tabs are present as labels
  but their contents appear nowhere in this capture pair: the
  dump was taken with "Usage" selected.
- We ship: nothing behind any tab, because there are no tabs.
  The one limits-type fact we do show, "Longest reply: " plus
  `Core.nativeMaxTokens()` plus " tokens" (QuickMenu.java lines
  97 to 99), sits in the single dialog message instead of under
  a "Limits" tab.
- Fix: build the tab shell from entry 3 and the Usage tab from
  entries 5 to 17. Do not invent contents for the Context,
  Limits, and Recovery tabs from this capture: their inner
  layouts are unverified and need their own captures before
  they can be drift-checked. As a placement note only, the
  "Longest reply" fact (1024 tokens by default, from
  core/01-config settings `max_tokens`) is a limits fact and
  belongs on the Limits tab once that tab is captured, not on
  the Usage tab.

### 5. Percent ring missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: the top card of the Usage tab, bounds
  [53,694][1027,1051], holds a circular progress ring on the
  left: a ProgressBar, bounds [95,736][368,1009], with two
  centred text lines inside it: "0%", bounds [190,819][274,892],
  and "used" under it, bounds [202,892][262,926]. In the PNG the
  ring is a light grey circle with the percent in large dark
  text.
- We ship: no ring, no percent figure anywhere. The dialog says
  only "Context window: 4,096 tokens" (QuickMenu.java line 97).
- Fix: draw a ring (a custom View with an arc, or the same
  ProgressBar-in-circle shape the reference dump shows) whose
  percent is estimated used tokens divided by 4096, formatted
  as a whole percent like the reference's "0%", with the word
  "used" under it.

### 6. Context Window summary line: format and number style differ

- Capture: 21-ui.xml.
- Reference: to the right of the ring, three stacked items:
  "Context Window", bounds [410,780][686,827]; then
  "0 / 256K", bounds [410,838][615,895], that is used count,
  space, slash, space, compact window total; then the free pill
  from entry 7.
- We ship: one line, "Context window: 4,096 tokens", with a
  comma-grouped full number, a colon, and the word "tokens".
  Different capitalisation ("Context window" vs the reference's
  "Context Window"), different shape, no used count at all.
- Fix: label "Context Window", value line in the reference
  shape: estimated used, " / ", compact total. With our real
  numbers an empty chat reads "0 / 4K".

### 7. "256K free" pill missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: under the "0 / 256K" line, a small light blue pill
  reading "256K free", bounds [436,917][568,954]. It is the
  compact free-token count, window minus estimated used.
- We ship: no free count in any form. The QuickMenu dialog never
  states free space; PlusSheet.java line 30 and MainActivity.java
  line 171 state only that tokens used are not reported.
- Fix: add the pill under the summary line, text in the same
  shape: compact free count plus " free". An empty chat on our
  engine reads "4K free".

### 8. "What fills the context" section missing

- Capture: 21-ui.xml.
- Reference: a whole section under the ring card, container
  bounds [53,1083][1027,1774], headed "What fills the context",
  bounds [95,1125][444,1172], containing the stacked bar
  (entry 9), the five breakdown rows (entry 10), and the
  estimation note (entry 12).
- We ship: no breakdown section on any surface. Nothing in
  QuickMenu.java, PlusSheet.java, or MainActivity.java breaks
  the window into parts.
- Fix: add the section, heading text exactly "What fills the
  context", in the reference order: heading, stacked bar, rows,
  note.

### 9. Stacked breakdown bar missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: directly under the "What fills the context"
  heading there is a horizontal stacked bar view, bounds
  [95,1149][985,1275] in the dump's overlapping layout (in the
  PNG it renders as one full-width rounded bar under the
  heading). Each segment's width is that row's share of the
  window; in the capture the bar is entirely the light grey of
  free space because everything else is 0.
- We ship: no bar of any kind.
- Fix: add a single horizontal bar whose segments follow the
  five rows of entry 10 in order, widths proportional to each
  row's estimated tokens over 4096, segment colours matching
  the row dots.

### 10. Breakdown rows: labels, order, and colour dots missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: five rows, in this exact order, each with a small
  coloured dot before the label (dots are PNG-only; in the XML
  each row is label, count, percent):
  1. "Messages", dot dark blue, "0", "0.0%"
  2. "Tool definitions", dot mauve/purple, "0", "0.0%"
  3. "System Prompt", dot slate grey-blue, "0", "0.0%"
  4. "Meta Context", dot grey, "0", "0.0%"
  5. "Free space", dot light grey, "256K", "100.0%"

  Label bounds run from x=142, counts sit at x=747 to 769,
  percents at x=790 to 927, one row roughly every 81 px
  starting at y=1260.
- We ship: none of these rows, labels, or dots exist anywhere
  in the shell.
- Fix: build the five rows with these exact labels in this
  exact order, each with a coloured dot. Values come from the
  estimation pattern in the header of this file: Messages from
  the current thread's message characters / 4; Tool
  definitions, System Prompt, and Meta Context are a true 0
  today because `ChatRunner` sends only the single user text
  through `ChatEngine` to `LocalProvider.generate`, with no
  tools, no system prompt, and no wrapper text; Free space is
  4096 minus the sum. When any of those inputs later becomes
  real (tools, a system prompt), its row must start estimating
  from that text's length in the same pass, not stay at 0.

### 11. Breakdown number formats differ from anything we ship

- Capture: 21-ui.xml.
- Reference: counts for the four content rows are plain
  integers ("0"); the Free space count is compact ("256K");
  every percent carries one decimal ("0.0%", "100.0%"). The
  ring percent by contrast is a whole number ("0%").
- We ship: the only number formats in our context text are
  comma-grouped full numbers with the word "tokens" after them
  ("4,096 tokens" in QuickMenu.java line 97, PlusSheet.java
  line 30, MainActivity.java line 170). No percents, no compact
  K form anywhere.
- Fix: one shared formatter for this sheet, used by the ring,
  the summary line, the pill, and the rows: whole percent in
  the ring, one-decimal percents in the rows, plain integers
  for content-row counts, compact K form (value / 1024, no
  decimals at our scale: "4K") for the window total and the
  free count. Per docs/RULES.md the "4 characters per token"
  divisor and the 4096 window must be named config values read
  from the existing settings (core/01-config `n_ctx`), not new
  literals; see entry 20.

### 12. The estimation honesty note is missing; we ship the opposite message

- Capture: 21-ui.xml.
- Reference: under the breakdown rows, bounds
  [95,1656][985,1732], the exact text: "Estimated from text
  length, about 4 characters per token. The provider's own
  count can differ a little."
- We ship: no estimation note, and instead a disclaimer that
  no numbers exist: QuickMenu.java line 99, "Tokens used in
  this chat: not reported by the local engine"; PlusSheet.java
  line 30, "Tokens used are not reported by the local engine.";
  MainActivity.java line 171, "Tokens used are not reported by
  the local engine."
- Fix: estimate like the reference does and carry its note.
  Our wording must stay honest about the source: the estimate
  is ours, from text length at about 4 characters per token,
  and the local engine reports no count of its own to differ
  from. Keep the reference's first sentence verbatim in shape
  ("Estimated from text length, about 4 characters per token.")
  and adapt the second sentence to the local engine, for
  example: "The local engine does not report its own count."
  Remove the three "not reported" lines as the sheet's whole
  answer; that phrasing survives only as this note.

### 13. Usage tab has an extra line the reference does not show: "Longest reply"

- Capture: 21-ui.xml (by absence: the Usage tab's full text
  set is the ring card, the breakdown, the note, and Session
  Tokens; no reply-length line appears anywhere in the dump).
- Reference: nothing about a maximum reply length on the Usage
  tab.
- We ship: QuickMenu.java lines 97 to 99 put "Longest reply: "
  plus `Core.nativeMaxTokens()` plus " tokens" as the middle
  line of the dialog, between the window line and the tokens
  used line.
- Fix: drop the line from the Usage surface. The fact itself
  is real (1024 by default from core/01-config `max_tokens`)
  and belongs with the Limits tab content once that tab is
  captured (see entry 4); it is not a Usage element.

### 14. "Session Tokens" section missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: after the breakdown section, a section headed
  "Session Tokens", bounds [64,1817][311,1864], followed by a
  two-column grid of cards (entry 15).
- We ship: no session token section, no counters, nothing that
  accumulates across turns. `ChatEngine.java` logs per-turn
  diagnostics ("generate start, chars=" plus the input length)
  but keeps no running totals, and no surface displays any.
- Fix: add the "Session Tokens" section under the breakdown,
  fed by running totals the run layer accumulates per session
  (see entries 15 and 16 for what the values may honestly be).

### 15. Session Tokens cards: layout, labels, and value-over-label order missing

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: cards in two columns. First row fully visible:
  - Left card, bounds [53,1896][529,2056]: value "0", bounds
    [90,1928][117,1985], over label "Fresh input tokens",
    bounds [90,1990][316,2024].
  - Right card, bounds [550,1896][1027,2056]: value "0",
    bounds [587,1928][614,1985], over label "Cached tokens
    (hits)", bounds [587,1990][843,2024].

  In the PNG each card is a light grey rounded card with the
  number large on top and the label small underneath.
- We ship: no cards.
- Fix: build the two-column card grid with value over label,
  starting with these two cards with these exact labels:
  "Fresh input tokens" and "Cached tokens (hits)".

### 16. Second row of Session Tokens cards exists in the reference; its labels are not in the capture

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: a second card row starts below the first, left
  card bounds [53,2088][529,2127] and right card bounds
  [550,2088][1027,2127], each holding a value "0" (bounds
  [90,2120][117,2127] and [587,2120][614,2127]). Both cards are
  cut off by the bottom of the scroll area in the PNG and the
  XML, so their labels are not present in either file. There
  are at least four Session Tokens cards; only two labels are
  known.
- We ship: no cards at all.
- Fix: build the grid so it scrolls to at least two rows, but
  do not invent the second row's labels. They are unverified
  in this capture pair and need a scrolled capture of the same
  sheet before the row can be named or drift-checked.

### 17. Cached tokens card has no local equivalent; faking it would break the honesty pattern

- Capture: 21-ui.xml ("Cached tokens (hits)", see entry 15).
- Reference: the card reads "0", a provider prompt-cache
  counter.
- We ship: nothing comparable. The local bridge
  (`LocalProvider.generate` into `LlamaBridge.nativeGenerate`)
  exposes no cache hit count, and no Java code tracks one.
- Fix: keep the card and the exact label for shape parity, but
  its value must be an honest local statement: either a real 0
  with the estimation note's coverage (there is no prompt cache
  reporting in the local engine, so no hits are recorded), or
  the value rendered as not reported. Do not estimate cached
  tokens from text length; there is nothing to estimate from.
  The same rule applies to "Fresh input tokens": if it is
  filled from our cumulative input characters / 4, it is an
  estimate and must be covered by the estimation note (entry
  12), extended to name the Session Tokens cards.

### 18. Close control: pinned full-width pill vs dialog button

- Capture: 21-ui.xml and 21-context-and-limits.png.
- Reference: the Close control sits outside and below the
  scroll area, in its own footer container, bounds
  [53,2127][1027,2337]; the button itself, bounds
  [53,2170][1027,2296], is a full-width light blue pill with
  centred text "Close", bounds [492,2206][588,2259]. It stays
  pinned while the content above it scrolls.
- We ship: "Close" as the AlertDialog positive button
  (QuickMenu.java line 101), a small text button in the
  dialog's button bar, position and shape set by the stock
  dialog.
- Fix: a full-width pill button labelled "Close" pinned at the
  bottom of the sheet, below the ScrollView, dismissing the
  sheet. The label already matches; the shape and pinning are
  the drift.

### 19. Scroll behaviour: one scrolling content region vs a fixed dialog message

- Capture: 21-ui.xml.
- Reference: title and tab bar are fixed; everything from the
  ring card to the Session Tokens cards lives in one
  ScrollView, bounds [53,657][1027,2127], `scrollable=true`;
  the footer Close row is outside it. The second Session
  Tokens row is already partially below the fold in the
  capture, which is what proves the region scrolls.
- We ship: a fixed three-line dialog message that cannot
  scroll and has no room for the reference's content.
- Fix: comes with entries 1 and 18: fixed header (handle,
  title, tabs), one scrolling body, pinned footer.

### 20. The window number is hard-coded in three places and divorced from its source

- Capture: not a visual item; this is our-side drift against
  docs/RULES.md ("Nothing hard coded. Every value, limit, label,
  and threshold is a named entry in core/01-config").
- Reference: shows one window value, "256K", used consistently
  by the ring, the summary line, the free pill, and the free
  space row.
- We ship: the literal string "4,096" written out in three
  separate places: QuickMenu.java line 97 ("Context window:
  4,096 tokens"), PlusSheet.java line 30 ("Context window:
  4,096 tokens. ..."), and MainActivity.java line 170
  ("Context window: 4,096 tokens"). The actual loaded value
  lives elsewhere: `LocalProvider.CTX_TOKENS` (4096), itself a
  Java constant over the core/01-config `n_ctx` setting. If the
  configured window ever changes, all three strings lie at
  once, each in a different words shape.
- Fix: the rebuilt sheet reads the window from one source,
  `LocalProvider.CTX_TOKENS` (which mirrors the core/01-config
  `n_ctx` setting), and formats it through the shared formatter
  from entry 11. The other two surfaces (entries 21 and 22)
  must read the same source or stop stating the number.

### 21. Second surface: PlusSheet's "Context and Usage" row contradicts the sheet

- Capture: 21-ui.xml (the reference has exactly one context
  surface, titled "Context & limits").
- Reference: one entry point, one sheet, title "Context &
  limits".
- We ship: PlusSheet.java lines 28 to 33 add a different
  surface in the composer plus sheet: a non-clickable row
  titled "Context and Usage" (a title the reference never
  uses), with subtitle "Context window: 4,096 tokens. Tokens
  used are not reported by the local engine." when a model is
  selected, or "No model loaded yet." when none is. It cannot
  be tapped and leads nowhere, so the plus sheet and the quick
  menu tell the context story in two different wordings, and
  neither matches the reference sheet.
- Fix: make the plus sheet row open the same rebuilt
  "Context & limits" sheet (same title, same content), or
  reduce it to a one-line summary in the sheet's own formats
  (for example the compact used / total from entry 6) that
  opens the sheet on tap. One surface, one wording. The
  "No model loaded yet." state also needs a sheet equivalent:
  the reference capture was taken with a provider active, so
  the no-model sheet state is unverified in the reference; the
  honest local version shows the window from config with all
  estimates at 0, or the same "No model loaded yet." line in
  place of the numbers, and that choice is ours to state, not
  the reference's.

### 22. Third surface: per-reply "Reply details" repeats the stale context text

- Capture: 21-ui.xml (the reference sheet is a standalone
  surface; no per-reply context block appears in this lane's
  capture).
- Reference: context facts live in the "Context & limits"
  sheet.
- We ship: MainActivity.java lines 164 to 172 bake two context
  lines into every reply's details text: "Context window:
  4,096 tokens" and "Tokens used are not reported by the local
  engine.", shown through the "Reply details" AlertDialog. It
  is the same hard-coded literal and the same not-reported
  disclaimer as entries 12 and 20, in a third place.
- Fix: when the sheet lands, the reply details either drop
  both lines (context lives in the sheet) or replace them with
  this reply's own estimated tokens (reply characters / 4,
  labelled as an estimate under the same honesty pattern).
  Keeping a per-reply copy of the window literal is the drift,
  whichever option is picked.

### 23. Ordering of information inside the surface differs

- Capture: 21-context-and-limits.png and 21-ui.xml.
- Reference order, top to bottom: drag handle; title
  "Context & limits"; tab bar (Usage, Context, Limits,
  Recovery); ring card (ring, "Context Window", used / total,
  free pill); "What fills the context" (stacked bar, Messages,
  Tool definitions, System Prompt, Meta Context, Free space,
  estimation note); "Session Tokens" (card grid); pinned
  "Close".
- We ship: dialog title, then a three-line message in the
  order window, longest reply, tokens used, then the button.
  No section order exists to compare beyond that, which is
  itself the drift: our three lines are a compressed, reordered
  subset that drops the breakdown and session sections entirely
  and promotes a limits fact (entry 13) into the middle.
- Fix: build to the reference order above, section for
  section, with our real numbers substituted per the header of
  this file.

## Summary

23 drift entries. The headline: the reference is a full tabbed
bottom sheet (Usage / Context / Limits / Recovery) with a percent
ring, a five-row estimated breakdown with an honesty note, and a
Session Tokens card grid. We ship a three-line stock AlertDialog
from QuickMenu, plus two extra surfaces (PlusSheet, reply details)
that repeat a hard-coded "4,096 tokens" and a "not reported"
disclaimer. Only the Usage tab's contents are verified by this
capture pair; the Context, Limits, and Recovery tab contents and
the second-row Session Tokens labels are explicitly unverified
and need their own captures (entries 4 and 16).

---

## Addendum 2026-12-20: source code cross-check (lane CONTEXT & LIMITS)

Entry 24 comes from reading the AndroidHarness source code
directly (`~/workspace/phone-agent-rust/source/androidharness`),
not from captures. Format follows the entries above.

## Entry 24: In code, the context ring and its popover exist only in Code, and long press opens the popover directly

- Code: `ui/chat/components/ContextWindowButton.kt`:
  `rememberContextRing` returns null when
  `state.conversation.isChat` is true, so Chat conversations
  have a plain plus button with no ring and no Context and
  Usage menu item. In Code, `ContextRingPlusButton` wires a
  tap to the plus menu and a long press straight to
  `ContextWindowPopover`: a 280 dp dropdown with the used and
  limit line, a thin progress bar, remaining tokens, the
  estimate note, cached token hits and the overall cache hit
  rate, and two buttons, "Context/limits" (opens the tabbed
  sheet this lane specified) and "Compact".
- Reference: the captures behind entries 1 to 23 show the
  tabbed sheet and the plus sheet, but no capture shows the
  long press popover, and no entry records that the ring is
  Code only.
- We ship: `PlusSheet.java` always shows the Context and Usage
  row with the ring icon in our single chat surface, and
  `ContextSheet` opens from that row's tap. There is no long
  press route on the plus button and no popover surface.
- Fix: no change while Chat and Code share one surface: our
  row is the honest merged form. When the Code and Chat
  surfaces split, the ring and the Context and Usage row
  belong to Code only, and the plus button needs the long
  press popover with the cached tokens and hit rate lines and
  the Compact button, ahead of the tabbed sheet.
- Class: slot visual language for a later split (the Code and
  Chat separation), not a defect in the current merged
  surface. Recorded so the split does not lose it.
