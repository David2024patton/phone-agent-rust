# Drift 07: Sheets, Picker, Popups, Menus (AlphaAide v0.10.1)

Lane: SHEETS, PICKER, POPUPS, MENUS. Analysis only, no code was changed.

Reference: `harness-captures/captures/` 17-plus-sheet.png, 18-permissions-sheet.png,
37-dark-plus-sheet.png, 38-dark-permissions.png, 15-model-picker.png,
16-model-picker-scrolled.png, 39-dark-model-picker.png, 19-thinking-popup.png,
20-more-options-menu.png, and XML dumps 17-ui.xml, 18-ui.xml,
15-model-picker-ui.xml, 16-ui.xml, 19-ui.xml, 20-ui.xml.
Screen geometry below is in capture pixels on the 1080 x 2400 captures.
Dark colors were pixel-sampled from 37, 38, 39.

Ours: `app-android/src/net/itak/phoneagent/` PlusSheet.java, PermissionsSheet.java,
ModelPickerSheet.java, ThinkingPopup.java, QuickMenu.java, SheetUi.java, plus
UiSettings.java (rung names and blurbs) and UiTheme.java (colors).

## Verified matches (no drift, for the record)

- Plus sheet row titles and order: "Context and Usage", "Photo or image",
  "Any file", "Auto send", "Schedule message". Auto send subtitle matches
  word for word: "Send the prompt automatically once you stop speaking, without
  waiting for the send button." Right state text "OFF" matches. Schedule
  subtitle for an empty composer, "Write a message first", matches.
- Permissions: all four rung titles and explanations match word for word, in
  order: "Confirm everything" / "Ask before each tool action, including reads.",
  "Confirm risky actions" / "Read freely. Ask before edits and commands.",
  "Full auto" / "Run automatically with workspace and command safeguards.",
  "Full access" / "Run without approvals, workspace limits or command
  safeguards." Hand, shield and open-lock icons match in kind; "Full access"
  title is warning orange in both.
- Model picker: title "Choose a model" and search hint "Search models or
  providers" match. "Switch provider" label matches.
- Thinking popup: title "Thinking level" and the three row labels match
  (subject to the ellipsis entry T5 below).
- QuickMenu: all 13 reference items are present, none missing, none extra as
  rows, in the same order, with the same two divider positions (after
  "Command palette", after "Context & limits"). First three rows have no icon
  in both. Undo row is greyed in both.

---

## A. Plus sheet (PlusSheet.java, SheetUi.cardSheet)

### A1. Sheet geometry and anchoring
- Capture: 17-ui.xml, 37-dark-plus-sheet.png. The sheet is a floating card at
  bounds [58,1260][825,2083]: about 71% of screen width, anchored to the LEFT
  edge and the bottom, rounded on all four corners, no drag handle.
- Ours: SheetUi.cardSheet centers the card horizontally at width = screen
  minus 2 x PAD_ROOT (16dp), so it is near full width and centered, with a
  16dp bottom margin.
- Fix: give the plus sheet its own left-anchored card shape at about 71%
  width, flush to the bottom area above the composer, all corners rounded.

### A2. Hairline dividers and row grouping missing
- Capture: 17-plus-sheet.png, 37-dark-plus-sheet.png. Full-width hairlines
  divide the card into groups: after "Context and Usage", after "Any file",
  and after "Auto send". There is NO divider between "Photo or image" and
  "Any file" (they are one group).
- Ours: PlusSheet adds no divider views at all; all five rows sit in one
  undifferentiated stack with only ROW_PAD_V spacing.
- Fix: add hairline dividers after the Context row, after the Any file row,
  and after the Auto send row.

### A3. Context and Usage subtitle text is wrong in both states
- Capture: 17-ui.xml: "Context usage will appear after the first request."
  37-dark-plus-sheet.png (after use): "23.7K / 256K tokens used", that is the
  format "<used> / <window> tokens used".
- Ours: PlusSheet builds "Context window: 4,096 tokens. Tokens used are not
  reported by the local engine." when a model is loaded, and "No model loaded
  yet." when none is. Neither string appears in the reference.
- Fix: use "Context usage will appear after the first request." before the
  first request, and the "<used> / <window> tokens used" format after.

### A4. Context row is clickable in the reference, dead in ours
- Capture: 17-ui.xml: the Context row container [74,1286][809,1437] has
  clickable=true, same as the Photo and Any file rows.
- Ours: PlusSheet passes a null click listener for the Context row, with the
  comment "information only, not clickable".
- Fix: make the Context row tappable like the reference (destination is
  outside this lane's captures).

### A5. Extra footer line that the reference does not have
- Capture: 17-ui.xml, 37: the card ends with the Schedule message row; there
  is no text below it.
- Ours: PlusSheet appends a footer TextView: "Auto send applies when voice
  input lands in Phase 13."
- Fix: delete the footer line.

### A6. Schedule message disabled state and second subtitle
- Capture: 17-ui.xml: the Schedule row container [74,1931][809,2057] is
  enabled=false (the whole row, icon included, is disabled), while its child
  texts stay enabled=true. Subtitle is "Write a message first".
- Ours: the row is built with muted colors and no click listener, but the row
  view itself is never disabled. With text in the composer ours also swaps
  the subtitle to "Scheduling is not built yet"; no capture shows that state,
  so that string is unverified against the reference.
- Fix: set the row disabled at the container level; drop or re-verify the
  "Scheduling is not built yet" variant.

### A7. Context icon is a progress ring with an accent arc
- Capture: 37-dark-plus-sheet.png: the Context icon is a thin circular ring
  (target/gauge) with a short light-blue arc segment at the top, on a dark
  tint. In 17 (light) it is the same ring in grey.
- Ours: PlusSheet uses R.drawable.ic_context tinted flat COLOR_MUTED for the
  whole glyph; there is no accent arc element.
- Fix: draw the ring with the accent arc segment, or tint the arc portion
  COLOR_BADGE_TEXT / accent separately from the ring.

---

## B. Permissions sheet (PermissionsSheet.java)

### B1. Extra subtitle line under the title
- Capture: 18-ui.xml: after the "Permissions" title [232,1350][431,1397] the
  first rung row starts immediately at y=1423. There is no explanatory text
  anywhere in the sheet.
- Ours: PermissionsSheet adds a subtitle: "The standing order the app's tools
  will obey as tools land (Phase 7)."
- Fix: delete the subtitle line.

### B2. Title style: regular and smaller in the reference
- Capture: 18-ui.xml, 38-dark-permissions.png: "Permissions" occupies
  [232,1350][431,1397], 47px tall (about 17sp), regular weight, in the PNG it
  renders in plain white, not bold.
- Ours: the title uses UiTheme.TEXT_TITLE (20sp) with bold=true.
- Fix: render the sheet title at body-plus size, regular weight.

### B3. Full auto bolt icon tint is pale red, not badge blue
- Capture: 38-dark-permissions.png: the bolt icon pixel-samples to #F2B8B5
  (pale red/pink). In 18 (light) the bolt is solid red.
- Ours: RUNG_TINTS for Full auto is UiTheme.COLOR_BADGE_TEXT (#9CC2FF, light
  blue).
- Fix: add a pale-red color for the bolt tint in dark (solid red family in
  light) and use it for rung index 2.

### B4. Sheet geometry and anchoring
- Capture: 18-ui.xml: card bounds [190,1308][957,2083], about 71% of screen
  width, sitting right of center, bottom anchored, rounded all corners, no
  drag handle. Text column starts at x=333, giving the icons a wide zone.
- Ours: SheetUi.cardSheet makes the card screen width minus 32dp, centered,
  so it is much wider than the reference and the icon zone is only
  ICON_GLYPH (22dp) plus GAP.
- Fix: match the narrower card width and wider icon column (see A1; the two
  cards share the same family of shape but different left offsets, 58 vs 190,
  so the fix is per-sheet anchoring, not one shared width).

---

## C. Model picker (ModelPickerSheet.java, SheetUi.bottomSheet)

### C1. "All chats" scope chip is entry-point dependent; ours always shows it
- Capture: 15-model-picker-ui.xml (picker opened from Providers): the header
  row contains ONLY "Choose a model" [42,473][933,526] and the Close view
  [970,473][1023,526]. There is no scope chip node at all.
  39-dark-model-picker.png (picker opened from chat): the chip IS present,
  as plain accent-blue text "All chats" with a down chevron, no pill
  background.
- Ours: headerRow always builds the chip, in every context, as COLOR_BADGE_TEXT
  text with a chevron, and the class comment says it is decorative and takes
  no tap.
- Fix: show the chip only for the chat entry point, hide it for the Providers
  entry point.

### C2. Sheet background color (dark)
- Capture: 39-dark-model-picker.png: sheet background pixel-samples to
  #121316 (near black, neutral).
- Ours: SheetUi.bottomSheet fills UiTheme.COLOR_SURFACE, #1A1F27, which is
  lighter and visibly blue-grey against the reference.
- Fix: give the model picker the #121316 family background (named config
  value, per repo rules).

### C3. Drag handle size and color
- Capture: 15-model-picker-ui.xml: "Drag handle" bounds [498,367][582,378],
  84px wide x 11px tall (about 30dp x 4dp), and in 39 it renders light grey.
- Ours: SheetUi.handle is HANDLE_W=40dp wide (about 112px) and colored
  COLOR_EDGE (#2B323C), which is nearly invisible on the dark sheet.
- Fix: handle about 30dp wide, light grey (muted family), 4dp tall.

### C4. Search field shape, height, and fill
- Capture: 15-model-picker-ui.xml: the search box is [42,562][1038,709],
  147px tall (about 52dp), a rounded rectangle with a light outline; in 39
  its interior pixel-samples to #121316, identical to the sheet background
  (outline only, no fill). Magnifier icon at the left, hint text starting at
  x=179.
- Ours: searchRow is a short pill (vertical padding GAP only) with
  RADIUS_INPUT (24) and a filled COLOR_SURFACE background plus edge stroke,
  so it reads as a filled capsule roughly 40dp tall.
- Fix: tall (about 52dp) rounded-rect field, outline only, transparent
  interior.

### C5. What scrolls: reference scrolls search, provider row, tabs and list together
- Capture: 15-model-picker-ui.xml: one scrollable region [0,562][1080,1883]
  contains the search field, Switch provider row, tabs, count line, and the
  model rows. 16-ui.xml (scrolled) shows the search and provider rows gone
  off the top while the header "Choose a model" and the footer stay pinned.
- Ours: only the model list is inside the ScrollView; search, provider row,
  tabs, and count line are fixed above it.
- Fix: put search, provider row, tabs, count, and rows in one scroll area;
  keep only the header row and the footer pinned.

### C6. Switch provider trailing note text
- Capture: 15-ui.xml: "All providers" [515,775][690,811].
  39-dark-model-picker.png: "Harness" (the current provider's name).
- Ours: providerRow hardcodes the note "On-device". That string appears in
  neither capture; the reference shows either the all-providers label or the
  current provider name.
- Fix: show the current provider name (or "All providers" in the Providers
  context).

### C7. Switch provider icon is swap arrows, not a branch
- Capture: 15-model-picker.png, 39: the pill's icon is a horizontal
  two-arrow swap glyph (left arrow over right arrow).
- Ours: providerRow uses R.drawable.ic_branch (a branching/fork glyph).
- Fix: use a swap-horizontal icon. (Same wrong glyph recurs in ThinkingPopup,
  entry T6.)

### C8. Tabs: reference shows one tab, ours ships three
- Capture: 15-model-picker-ui.xml and 16-ui.xml: the only tab node is
  "All models" [42,877][265,1003], a single selected pill. No "Recent" and
  no "Favourites" nodes exist in either dump.
- Ours: TAB_LABELS is {"All models", "Recent", "Favourites"} and rebuildTabs
  always renders all three.
- Fix: remove the Recent and Favourites tabs, or gate them to whatever state
  makes the reference show them; as captured, the picker has one tab.

### C9. Selected-state fill is slate, ours is saturated blue; current card has a border
- Capture: 39-dark-model-picker.png: the selected "All models" tab fill and
  the current model card fill both pixel-sample to #3F4759 (muted slate).
  The current card also carries a thin light periwinkle outline. In 15
  (light) the current card fill samples to #DBE2F9 with the same outline.
- Ours: segButton selected state and the current modelRow background both use
  COLOR_USER_BUBBLE (#2563EB, saturated blue), and the row background is
  UiTheme.rounded with no stroke, so there is no outline.
- Fix: selected fill #3F4759 family in dark, plus a 1dp light stroke on the
  current model card.

### C10. Count line format: "15 models · Show all"
- Capture: 15-ui.xml: "15 models · Show all" [42,1048][755,1084], one text
  combining the count, a middle dot, and a Show all toggle label.
- Ours: rebuild sets countView to `visible.size() + " models"`, plain count
  only, no "· Show all".
- Fix: render "<N> models · Show all" (with its collapsed/expanded state).

### C11. "Edit list" button missing
- Capture: 15-ui.xml: "Edit list" text button [787,1047][901,1086] on the
  right of the count line. Also visible in 39.
- Ours: nothing at that position. The ModelPickerSheet class comment says
  the edit-list icon is "deliberately absent"; deliberate or not, it is
  drift against the reference.
- Fix: add the "Edit list" text button on the count line.

### C12. "Refresh models" icon button missing
- Capture: 15-ui.xml: a "Refresh models" view [973,1043][1020,1090] in a
  button at the far right of the count line, a circular-arrow glyph.
- Ours: no refresh control anywhere in the sheet.
- Fix: add the refresh icon button right of "Edit list".

### C13. Model row subtitle format
- Capture: 15-ui.xml: row subtitles are provider facts:
  "Harness · Current · 256K ctx" for the current model,
  "Harness · 262K ctx", "Harness · 1M ctx", "Harness · 200K ctx" for others
  (16-ui.xml).
- Ours: modelRow subtitle is a download state: "On this phone",
  "On this phone - Current", or "<sizeText> - not downloaded". No provider
  name, no Current marker in that position, no context size. ModelEntry has
  no provider or context-size field at all, so the data is missing, not just
  the rendering.
- Fix: carry provider name and context size on the entry and render
  "<Provider> · [Current ·] <ctx>".

### C14. Capability chips line missing (Thinking / Tools / Images)
- Capture: 15-ui.xml: every row has a chips line of icon-plus-label items:
  "Thinking" (content-desc "Thinking: Reported by this provider"),
  "Tools" ("Tools: Reported by this provider"), and on some rows "Images"
  ("Images: Reported by this provider"). Visible in 15, 16, and 39.
- Ours: modelRow renders title and one subtitle only; there is no chips
  line, and ModelEntry carries no capability flags.
- Fix: add per-model capability flags and the icon-plus-label chips row.

### C15. Rate line missing
- Capture: 15-ui.xml and 16-ui.xml: every row ends with
  "Kilo · ~200 req/hour per IP" [151,1314][516,1350].
- Ours: no third line exists in modelRow.
- Fix: add the provider rate line under the chips line.

### C16. Provider tile: letter, size, and shape
- Capture: 15-ui.xml: the tile is [53,1224][127,1298], 74px square (about
  26dp), a rounded square holding the letter "H", the PROVIDER's initial
  (Harness), identical on every row regardless of model.
- Ours: the tile is ICON_TILE (40dp, about 112px) and shows
  firstLetter(e.title), the MODEL's first letter, so it changes per model
  and is much larger than the reference tile.
- Fix: 26dp rounded-square tile with the provider initial.

### C17. Favourite star sits outside the row card, in its own button column
- Capture: 15-ui.xml: the row card spans [53,1145][901,1376]; the favourite
  star is a separate button at [902,1199][1028,1325] with the star glyph at
  [941,1238][988,1285] (47px), OUTSIDE and to the right of the card, for
  every row.
- Ours: the star box (STAR_BOX=40dp) is added inside the same row layout,
  after the check badge, so the star is inside the current row's colored
  background and shifts the row's right edge.
- Fix: move the star into its own fixed column outside the row card.

### C18. Selected check shape and placement
- Capture: 15-ui.xml: the "Selected" view [856,1238][901,1283] sits INSIDE
  the card at its right edge; in 15 and 39 it renders as a check inside an
  outlined circle, about 45px.
- Ours: checkBadge is a 30dp ring (GradientDrawable oval stroke in
  COLOR_ON_ACCENT) with an 18dp check, placed between the text column and
  the star, so it is larger and positioned differently relative to the card
  edge.
- Fix: small check-in-circle glyph (about 16dp) flush to the card's right
  inner edge.

### C19. "Thinking only" toggle and "Model options" button missing
- Capture: 15-ui.xml, pinned between the list and the footer: left, a
  checkable pill [42,1883][379,2009] with a brain icon and the text
  "Thinking only" (CheckBox semantics, checked=false); right, a "Model
  options" button [913,1884][1039,2010] with a horizontal ellipsis glyph.
  Both also visible in 16 and 39.
- Ours: neither element exists. The class comment says the thinking-only
  filter is "deliberately absent"; it is still drift.
- Fix: add the pinned row: Thinking only toggle pill on the left, Model
  options ellipsis button on the right.

### C20. Footer scope label depends on entry point; ours is fixed
- Capture: 15-ui.xml and 16-ui.xml: "For this selection".
  39-dark-model-picker.png: "For all chats".
- Ours: footer always writes "For all chats", which matches only the chat
  entry point.
- Fix: pick the label from the entry context, as with C1.

### C21. Footer model subtitle is the provider name
- Capture: 15-ui.xml: under "kilo-auto/free" the footer line is "Harness".
  39 shows the same.
- Ours: footer subtitle is hardcoded "On-device model".
- Fix: render the current model's provider name.

### C22. Footer info button ("Selected model details") missing
- Capture: 15-ui.xml: a button at [913,2039][1039,2165] with a circled-i
  view, content-desc "Selected model details", at the right of the footer
  name block. Visible in 39 as a circled i.
- Ours: the footer has no info button.
- Fix: add the circled-i details button at the footer's right.

### C23. Footer button is disabled grey in the reference, live-looking in ours
- Capture: 15-ui.xml: the "Current model" button container
  [42,2185][1038,2311] is enabled=false. In 39 its fill pixel-samples to
  #27282B with grey text "Current model" followed by a plain check glyph.
- Ours: the button is a COLOR_SURFACE fill with a COLOR_EDGE border,
  COLOR_TEXT label, and a COLOR_ACCENT check (only when a current model
  exists); with no current model the label becomes "No model selected".
  Nothing about it reads as disabled, and the "No model selected" label has
  no reference counterpart in these captures.
- Fix: disabled-state styling (dark grey fill #27282B family, muted text,
  plain check after the text) for the current-model state.

---

## D. Thinking popup (ThinkingPopup.java)

### D1. Placement: top-left floating card, ours is a bottom card sheet
- Capture: 19-ui.xml: the popup card is [50,250][701,895], about 60% of
  screen width, anchored at the TOP LEFT, dropping down from under the
  header (below the thinking pill that opened it). Rounded all corners.
- Ours: ThinkingPopup uses SheetUi.cardSheet, which anchors the card to the
  BOTTOM of the screen at near full width.
- Fix: anchor this popup top-left under its trigger, about 60% width.

### D2. Body sentence is a different sentence
- Capture: 19-ui.xml: "This model manages its own effort." [92,381][616,420],
  directly under the "Thinking level" title.
- Ours: the body TextView says "Levels aren't reported for this model."
- Fix: use "This model manages its own effort." for this model state.

### D3. Extra "last reply" paragraph that the reference does not have
- Capture: 19-ui.xml: after the body sentence, the next element is the
  "Customize thinking" row at y=471. There is no other text block.
- Ours: ThinkingPopup adds a second paragraph: "Last reply used hidden
  thinking: yes/no. The local engine hides the thinking itself; only the
  answer is shown."
- Fix: delete the extra paragraph.

### D4. Divider between the header block and the rows missing
- Capture: 19-thinking-popup.png: a hairline runs across the card between
  the body sentence and the first row (rows begin at y=471 in 19-ui.xml).
- Ours: no divider view; title, body, extra paragraph, and rows stack
  directly.
- Fix: add the hairline after the header block.

### D5. "Switch model…" uses a single ellipsis character in the reference
- Capture: 19-ui.xml: the row text is "Switch model…" with the single
  character U+2026.
- Ours: ThinkingPopup writes "Switch model..." with three ASCII periods.
- Fix: use the single ellipsis character. (QuickMenu has the same defect on
  the Undo row; see E5.)

### D6. Row icons: switch icon is swap arrows; action icons are accent tinted
- Capture: 19-thinking-popup.png: "Customize thinking" has a list-with-pencil
  icon, "Add thinking level" a plus, and "Switch model…" the horizontal
  swap-arrows glyph; the plus and swap icons render in accent blue.
- Ours: rows use ic_plan, ic_plus, and ic_branch, all tinted COLOR_TEXT.
  The switch row therefore shows a branch/fork glyph instead of swap
  arrows, and no row icon carries the accent tint.
- Fix: swap-arrows drawable for the switch row; accent tint for the plus
  and switch icons.

---

## E. More-options menu (QuickMenu.java vs 20-more-options-menu)

### E1. Placement: top-right floating card, ours is a bottom sheet
- Capture: 20-ui.xml: the menu card is [287,128][1054,1978], about 71% of
  screen width, anchored at the TOP RIGHT (its top is at y=128, right under
  the header bar, below the overflow button that opened it), rounded on all
  corners, no drag handle.
- Ours: QuickMenu uses SheetUi.bottomSheet: full screen width, anchored to
  the bottom, rounded top corners only, with a drag handle.
- Fix: render this menu as a top-right floating card, no handle.

### E2. Extra "Quick Open" title header duplicates the first row
- Capture: 20-ui.xml: the first element inside the card is the "Quick Open"
  ROW [303,154][1038,280]. There is no separate title header.
- Ours: QuickMenu adds a bold TEXT_TITLE header "Quick Open", and then ALSO
  adds a "Quick Open" row as the first item, so the words appear twice,
  stacked.
- Fix: delete the header TextView; the row is the title.

### E3. Thinking row format: one combined label, not label plus right text
- Capture: 20-ui.xml: a single TextView "Thinking · On" [430,1010][644,1063]
  (middle dot separator), with a right chevron in the PNG.
- Ours: the row is built as label "Thinking" plus a right-aligned TextView
  "- Thinking" plus a chevron, which renders as "Thinking   - Thinking >":
  the word Thinking appears twice and the separator is a hyphen, not a
  middle dot.
- Fix: single label "Thinking · <state>", state here "On", keep the chevron,
  drop the right text.

### E4. Permission row format: one combined wrapping label
- Capture: 20-ui.xml: a single TextView "Permission · Confirm risky actions"
  [430,1120][911,1226] that wraps to two lines inside the label, with a
  right chevron.
- Ours: label "Permission" plus right-aligned TextView
  "- Confirm risky actions" plus chevron: hyphen separator, and the rung
  name is right-aligned on one line instead of wrapping with the label.
- Fix: single label "Permission · <rung name>" allowed to wrap, keep the
  chevron, drop the right text.

### E5. Undo row: ellipsis character, no right-side note, container disabled
- Capture: 20-ui.xml: the row text is "Undo file changes…" (single U+2026
  ellipsis), the row container [303,1826][1038,1952] is enabled=false, and
  there is no other text in the row.
- Ours: the label is "Undo file changes..." (three ASCII periods), and the
  row adds a right-side TextView "Nothing to undo" that the reference does
  not have; the row view itself is not disabled, only tinted muted.
- Fix: single ellipsis character, delete the "Nothing to undo" note, disable
  the row container.

### E6. Permission shield tint: accent blue in the reference, muted in ours
- Capture: 20-more-options-menu.png: the Permission row's shield renders in
  blue (accent family).
- Ours: the shield icon tint is COLOR_WARNING only when the rung is Full
  access, otherwise COLOR_MUTED (grey), so at the captured default rung
  (Confirm risky actions) ours shows a grey shield.
- Fix: tint the shield with the accent color at the normal rungs.

### E7. Context & limits icon is a chart-with-magnifier, ours reuses the gauge icon
- Capture: 20-more-options-menu.png: the "Context & limits" icon is a rising
  line chart combined with a magnifying glass (chart lens glyph).
- Ours: the row uses R.drawable.ic_context, the same ring/gauge drawable as
  the plus sheet's Context row (see A7).
- Fix: use a chart-plus-magnifier drawable for this row.

---

## Count

47 drift entries: A1-A7 (7, plus sheet), B1-B4 (4, permissions),
C1-C23 (23, model picker), D1-D6 (6, thinking popup), E1-E7 (7, quick menu).

---

## Addendum 2026-12-20: source code cross-check (lane SHEETS)

Entries A8 to A10 come from reading the AndroidHarness source
code directly (`~/workspace/phone-agent-rust/source/androidharness`),
not from captures. The captures did not show these states, so
the entries above missed them. Format follows the entries above:
capture or code source, reference, we ship, fix, class.

### A8. Plus menu: a Live Mode row exists in code that no capture showed

- Code: `ui/chat/components/MessageComposer.kt`,
  `ComposerLeadingButton`: when `onLiveMode` is not null (the
  Live Mode experiment is switched on), the plus menu carries a
  row after Auto send and before Schedule message: title
  "Live Mode", subtitle "Experimental" (strings
  `live_title` and `live_experimental` in
  `res/values/live_mode_strings.xml`), with a four bar Live
  glyph (`LiveGlyph` in the same file). A divider sits above it.
- Reference: the row is conditional, so its absence from the
  captures is consistent with the experiment being off on the
  capture device. It is still part of the menu's full shape.
- Ours: `PlusSheet.java` has no Live Mode row at any setting.
  Live Mode exists only as the Settings slot row (Phase 13).
- Fix: when the plus sheet gains its Live Mode state, add the
  row in the reference's place (after Auto send, before
  Schedule message, divider above), titled "Live Mode" with
  subtitle "Experimental", opening the Phase 13 surface. Until
  the experiment has a switch, the row stays absent, which
  matches the reference with the experiment off.
- Class: (b) slot visual language only. Live Mode is Phase 13.

### A9. Schedule message: five disabling reasons in code, and no row at all in Chat

- Code: `ui/chat/ChatScreen.kt` (the `scheduleUnavailableReason`
  when block at the composer call) plus
  `ui/chat/components/MessageComposer.kt` (the Schedule menu
  item is disabled whenever the reason is not null, and shows
  the reason as its subtitle). The reasons, in order: composer
  blank ("Write a message first"), a concept is attached
  ("Remove the concept attachment to schedule a..."), response
  context is attached ("Remove the response context to
  schedule a..."), any skill, attachment, file attachment or
  import is present ("Schedule a text message without
  attachments"), and no workspace is chosen ("Choose a
  workspace first"). String names in `res/values/ui_strings.xml`:
  `ui_write_a_message_first`,
  `ui_remove_the_concept_attachment_to_schedule_a`,
  `ui_remove_the_response_context_to_schedule_a`,
  `ui_schedule_a_text_message_without_attachments`,
  `ui_choose_a_workspace_first` (wording above is shortened
  where the string itself was not read in full).
  Separately: `onSchedule` is passed as null for Chat
  conversations (`if (state.conversation.isChat) null else`),
  so the Schedule row does not exist in the plus menu in Chat
  mode at all.
- Reference: entry A6 above verified only the blank composer
  state from capture 17. The other four states and the Chat
  mode absence are code only.
- Ours: `PlusSheet.java` implements exactly one state: empty
  composer shows the disabled row with "Write a message first";
  any text enables the row and opens the Phase 6 slot. The row
  shows in our single chat surface, which mixes Chat and Code.
- Fix: when the schedule feature and its neighbours land, the
  row needs all five reason states, and it should not render
  in a plain Chat conversation. For the current slot, the
  "Write a message first" state stays correct as far as it
  goes; the slot text should not claim scheduling works from
  every chat.
- Class: (b) slot visual language only. Scheduling is Phase 6
  in the app's slot labels.

### A10. Auto send: tapping it dismisses the plus menu in the reference

- Code: `ui/chat/components/MessageComposer.kt`, the Auto send
  `DropdownMenuItem`: `onClick = { expanded = false;
  onToggleAutoSend() }`. The menu closes, then the setting
  flips. Its right side state text is colored with the primary
  color when ON and the muted variant color when OFF.
- Reference: no capture shows the moment of the tap, so the
  entries above recorded only the row's static shape, which
  matches.
- Ours: `PlusSheet.java` toggles `UiSettings.autoSend` in
  place, updates the ON / OFF text, and keeps the sheet open.
  The state text is always the bold muted style.
- Fix: dismiss the sheet on tap, then flip the setting, and
  tint the ON state with the accent color. Small change to a
  live row, do it with the next plus sheet pass.
- Class: (a) real rendering change to a live row. The Auto send
  switch is real today.
