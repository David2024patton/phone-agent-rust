# Drift 04: Providers lane

Scope: AlphaAide v0.10.1 against the AndroidHarness reference captures.
Analysis only. No code was changed for this report.

Reference spec read:

- `11-providers.png` and `11-ui.xml`: the Providers list screen.
- `12-providers-scrolled.png` and `12-ui.xml`: the same Providers list
  screen. The two XML dumps are byte identical (same md5), and the two
  PNGs show the same content in the same position. Capture 12 adds no
  new rows: the Harness card is the last and only provider card, and
  the rest of the screen below it is empty.
- `27-settings-models-providers.png` and `27-ui.xml`: the Models and
  providers settings screen, top position.
- `28-models-providers-scrolled.png` and `28-ui.xml`: the same settings
  screen shifted up by about 46 px. The content and ordering are the
  same as 27, and no new rows appear below Fallbacks. Fallbacks is the
  last card on the screen.
- `13-ui.xml` and `14-ui.xml`: the Add provider sheet, step 1. There
  are no PNGs for this sheet because the reference app blocks
  screenshots of it with a secure flag. The XML text and bounds are
  the whole spec. Capture 13 is the sheet at the top of its list,
  capture 14 is the same sheet scrolled down; together they define
  the full row order.

Current implementation read: `ProvidersActivity.java` only. One
activity serves both entry points in our app: the Home door labeled
"Providers" and the Settings row labeled "Models & providers" both
start `ProvidersActivity`, and it always titles itself
"Models & providers". The reference has two different screens, with
"Manage providers" on the settings screen leading to the Providers
list screen. That one-screen-for-two mismatch sits under most of
the entries below.

What we ship today, in order: a top bar (text "<" back glyph plus
the title "Models & providers"), a section header "Working now",
either an empty note ("No local model downloaded yet. Open Local
models in Settings to fetch one.") or one card per downloaded local
model (model title, "On this phone - " plus size, chip icon in a
tile), an "On-device engine" card ("Every chat in this build runs
on this phone. Nothing leaves the device except the diagnostic
pulses you control."), then three tappable slot rows that open
`SlotActivity`: "Providers" with badge "Phase 1", "Fallback
routing" with badge "Phase 2", and "Server door" with badge
"Phase 14". Nothing else in the entries below exists in the file.

Phase labels used in the fixes, per the plan: Phase 1 providers,
Phase 2 router and fallbacks, Phase 14 server door. A fix that says
"labeled slot" means the screen carries the reference shape and
text with the phase named on it, and does not fake the function.

## A. Providers list screen (captures 11 and 12)

### 1. Screen title, subtitle, and back control

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: Back arrow icon at [12,145][138,271], content
  description "Back". Title "Providers" at [158,163][342,216].
  Directly under it, subtitle "Connect models and choose what
  powers your chats" at [158,216][892,252].
- We ship: Title "Models & providers", no subtitle anywhere, and
  the back control is a text "<" character in a headline sized
  TextView.
- Fix: Give the Providers list its own screen titled "Providers"
  with the subtitle "Connect models and choose what powers your
  chats" under it, and use the drawn back arrow icon, not a text
  glyph. The "Models & providers" title belongs only to the
  settings screen in section B.

### 2. Top link row: Global proxy and Select providers

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: First row under the header divider, two text links on
  one line: "Global proxy" at left, bounds [42,290][316,416] with
  text at [74,326][284,379], and "Select providers" at right,
  bounds [705,290][1038,416] with text at [737,326][1006,379].
  Both are clickable.
- We ship: No such row. Neither label exists in the file.
- Fix: Add the row in that position and order, left then right.
  "Global proxy" is a Phase 1 providers slot. "Select providers"
  is a Phase 1 providers slot (multi select mode for the list).

### 3. Add provider button

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: A full width filled pill button at
  [42,453][1038,579], centered label "+ Add provider" (plus sign
  plus the text "Add provider", text bounds [465,489][683,542]).
  It sits between the link row and the search field.
- We ship: No button. The closest thing is the "Providers" slot
  row far down the screen, which opens a text slot page, not the
  Add provider sheet in section C.
- Fix: Add the full width "+ Add provider" button in that
  position. Tapping it opens the Add provider sheet specified in
  section C as a Phase 1 providers labeled slot.

### 4. Search field: Search providers or models

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: An outlined text field (EditText) at
  [42,615][1038,783] with hint text "Search providers or models"
  at [84,678][638,741], directly under the Add provider button.
- We ship: No search field on this screen.
- Fix: Add the field with that exact hint, in that position.
  Filtering the provider and model list is Phase 1 providers
  function; the field shape and hint land with the screen.

### 5. Show disabled toggle chip and Search all models link

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: One row under the search field with two controls.
  Left: a pill chip "Show disabled", bounds [42,783][365,909],
  checkable and unchecked (checked=false). Right: a text link
  "Search all models", bounds [386,784][739,909], text at
  [418,820][707,873].
- We ship: Neither control exists.
- Fix: Add both controls in that order and state: chip off by
  default, link to its right. Both are Phase 1 providers slots.

### 6. Helper text under the filter row

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: Plain text at [42,909][1038,990], reading exactly:
  "Disabled providers stay searchable. Existing chats keep their
  model."
- We ship: No such text. Our only explanatory text on the screen
  is the on-device engine card body, which says something else.
- Fix: Add the sentence verbatim, directly under the Show
  disabled row and above the first provider card.

### 7. Provider card: Harness identity row

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: The one and only provider card is a filled, tinted
  card. Top row: a provider icon tile at the left, then the name
  "Harness" at [184,1069][319,1116], then under the name the
  status line "Built-in · 15/15 models · Active" at
  [184,1116][589,1152]. At the right of the same row is a
  vertical three dot overflow control at [881,1049][1007,1175],
  content description "Actions for Harness". The name area is
  clickable with content description "Select Harness", bounds
  [74,1037][880,1184].
- We ship: No Harness provider card at all. Our cards are
  downloaded local model files, titled with the model name, with
  the subline "On this phone - " plus a size, a chip icon, and no
  overflow control. Nothing shows a model count fraction, a
  Built-in marker, or an Active state.
- Fix: Build the provider card in the reference shape: icon tile,
  name, "Built-in · 15/15 models · Active" status line, and the
  "Actions for Harness" overflow at the right. The counts are
  data from the provider catalog (a named config value per
  RULES.md), never a hard coded literal. Provider cards
  themselves are Phase 1 providers; until then this is a labeled
  slot card in this shape naming Phase 1.

### 8. Provider card footer: Enabled switch and Manage models

- Capture: 11-ui.xml, 11-providers.png (same in 12).
- Reference: Second row inside the Harness card. Left: a switch
  style toggle at [74,1184][351,1310], checkable with
  checked=true, content description "Enable Harness", with the
  label "Enabled" at [227,1228][351,1267]; the PNG shows the
  switch on, with a check mark in the thumb. Right: a text link
  "Manage models" at [679,1185][1006,1311], text at
  [711,1221][974,1274].
- We ship: No enable toggle and no Manage models link, on any
  card.
- Fix: Add the card footer in that order: on by default toggle
  plus "Enabled" label at left, "Manage models" link at right.
  Toggling providers on and off is Phase 1 providers function.

### 9. Shipped content with no reference counterpart on this screen

- Capture: 11-ui.xml and 12-ui.xml, full node list.
- Reference: After the header, the screen is only: link row, Add
  provider button, search field, filter row, helper text, and the
  Harness card. There is no section header, no empty state note,
  and no engine explainer card.
- We ship: A "Working now" section header, an empty state note
  ("No local model downloaded yet. Open Local models in Settings
  to fetch one.") or downloaded model cards, and an "On-device
  engine" card with the body "Every chat in this build runs on
  this phone. Nothing leaves the device except the diagnostic
  pulses you control."
- Fix: Remove all three from the Providers list screen. Local
  model downloads already have their own home (Local models in
  Settings); they are not provider rows. If the engine note is
  kept anywhere, it moves off this screen, it does not sit in the
  provider list.

### 10. Slot rows conflated onto the wrong screen

- Capture: 11-ui.xml and 27-ui.xml compared.
- Reference: The Providers list screen has no slot or phase rows
  at all. Fallbacks live on the settings screen (entry 20), and
  the provider system is presented as the working list itself,
  not as a phase card.
- We ship: Three tappable slot rows stacked on this one screen:
  "Providers" / "Phase 1", "Fallback routing" / "Phase 2", and
  "Server door" / "Phase 14", each opening a generic SlotActivity
  text page.
- Fix: Split them up. The Providers list gets the real list shape
  from entries 1 to 8 (Phase 1 providers). Fallback routing moves
  to the settings screen as the Fallbacks card (Phase 2 router
  and fallbacks, entry 20). The server door belongs with the
  Custom endpoint row of the Add provider sheet (Phase 14 server
  door, entry 25), not as a third row here.

## B. Models & providers settings screen (captures 27 and 28)

### 11. Hero row under the title

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28, shifted up).
- Reference: Title "Models & providers" at [158,181][531,234]
  with the Back icon at [12,145][138,271]. Under the header, a
  hero row: a large tinted mascot icon tile at the left (about
  [56,342][218,505] in the PNG) and the two line text
  "Connections, models and fallback routing" at
  [268,368][1027,484]. Note the settings list row in our own
  Settings screen already uses that same sentence as its subline;
  on this screen it is the hero text.
- We ship: The title text matches, but there is no hero row and
  no mascot tile. The screen goes straight from the top bar to
  the "Working now" header. The back control is the text "<"
  glyph (see entry 1).
- Fix: Add the hero row in that position: large icon tile left,
  "Connections, models and fallback routing" right, above all
  cards.

### 12. Grouped card, row 1: Manage providers

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: The first card is a grouped card holding two rows.
  Row 1, bounds [42,568][1038,737], clickable: a key icon tile at
  left, title "Manage providers" at [226,604][575,657], subline
  "Add connections, sign in and choose models" at
  [226,662][889,701], and a right chevron. This row is the door
  to the Providers list screen in section A.
- We ship: No "Manage providers" row and no such subline. Our
  "Providers" / "Phase 1" slot row has a different title, no
  subline, a phase badge the reference does not have, and it
  opens a slot text page instead of the Providers list.
- Fix: Add the grouped card with this row first, exact title and
  subline, key icon, chevron, and have it open the Providers list
  screen. Phase 1 providers function behind the reference shape.

### 13. Grouped card, row 2: Read text in images, with toggle on

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28). The XML dump carries the row as one clickable view at
  [42,737][1038,1024]; the toggle itself is drawn in the PNG.
- Reference: Row 2 of the same grouped card, directly under
  Manage providers with no gap card between them. A document
  with scan corners icon tile at left. Title "Read text in
  images" at [226,769][601,822]. Body at [226,827][838,992],
  reading exactly: "For models that cannot see images, the text
  in your pictures and screenshots is read on this phone and
  sent instead. Works offline." At the right, a switch shown ON
  (blue track, thumb right) in both PNGs, occupying about
  [859,818][996,944] in 27.
- We ship: No such row, no such text, no toggle. The feature is
  not mentioned anywhere in ProvidersActivity.
- Fix: Add the row as the second row of the Manage providers
  grouped card, exact title and body, icon at left, switch at
  right, default on as captured. On device OCR is its own
  feature; until it lands this row is a labeled slot in the
  reference shape, and the switch state is a named setting, not
  a hard coded value.

### 14. Plan and execute card: header and description

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: A separate second card. Header "Separate plan and
  execute models" at [84,1103][776,1156]. Description at
  [84,1156][996,1279], reading exactly: "Configure models for
  dual planning. When activated from chat, planning runs with
  the plan model and execution runs with the execute model."
- We ship: No plan and execute card, no dual model concept on
  this screen at all.
- Fix: Add the card in this position (after the Manage providers
  grouped card, before Current configuration) with the header
  and description verbatim. The split itself is Phase 2 router
  and fallbacks territory; the card shape and text land now as a
  labeled slot naming that phase.

### 15. Plan model row

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: Inside the plan and execute card, first picker row,
  bounds [84,1294][996,1418], clickable. Label "Plan model" at
  [84,1311][307,1364], current value "kilo-auto/free" under it
  at [84,1364][287,1403], and a right chevron with content
  description "Choose Plan model model" at
  [933,1326][996,1389].
- We ship: No Plan model row and no model picker value anywhere
  on the screen.
- Fix: Add the row with that label, the current value as the
  subline, and the chevron. The value is data from the active
  configuration (named config), not a literal to copy into code;
  the captured value is "kilo-auto/free".

### 16. Execute model row

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: Second picker row in the same card, bounds
  [84,1418][996,1544], directly under Plan model. Label "Execute
  model" at [84,1435][384,1488], current value "kilo-auto/free"
  at [84,1488][287,1527], right chevron with content description
  "Choose Execute model model" at [933,1450][996,1513].
- We ship: No Execute model row.
- Fix: Add the row under Plan model, same shape: label, current
  value subline, chevron. Phase 2 router and fallbacks function
  behind the reference shape.

### 17. Current configuration table

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: A third card titled "Current configuration" at
  [79,1638][438,1685], holding a two column table. Label column
  x about 79 to 397, value column starting at x 429. Rows in
  order:
  1. "Model" : "Harness · kilo-auto/free"
  2. "Thinking" : "Off"
  3. "Context window · Code" : "1M" (the label wraps to two
     lines in the PNG, "Context window ·" then "Code"; in the
     XML it is one string, "Context window · Code")
  4. "Default permission" : "Confirm risky actions"
- We ship: No Current configuration card and none of these four
  label and value pairs. Nothing on our screen states the active
  model, thinking state, context window, or default permission.
- Fix: Add the card with the title and all four rows in that
  order and two column layout. Every value is read from the live
  configuration (named settings per RULES.md); the captured
  values above are the reference state, not literals to hard
  code.

### 18. Current configuration footnote

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28).
- Reference: Last line inside the Current configuration card, at
  [79,1968][763,2004]: "Model and thinking change from the chat
  header."
- We ship: No such line.
- Fix: Add the sentence verbatim as the card footer, under the
  Default permission row.

### 19. Fallbacks card

- Capture: 27-ui.xml, 27-settings-models-providers.png (same in
  28, where it is confirmed as the last card on the screen).
- Reference: A separate fourth card, bounds
  [42,2073][1038,2262], clickable as a whole. Title "Fallbacks"
  at [84,2115][237,2162]. Subline at [84,2173][707,2220]:
  "No default chain · Set backup models".
- We ship: A slot row titled "Fallback routing" with badge
  "Phase 2" and a slot page body ("When a provider hits a limit,
  the router steps to the next one and logs the switch. Arrives
  in Phase 2."). Wrong title, wrong subline (we have none), wrong
  screen position, and it is a row in a flat list instead of its
  own card at the bottom of the settings screen.
- Fix: Replace it with the Fallbacks card in this position and
  shape: title "Fallbacks", subline "No default chain · Set
  backup models", whole card tappable. The chain editor behind
  it is Phase 2 router and fallbacks; the card names that phase
  as a labeled slot until the editor lands.

### 20. Card grouping and screen order, whole screen

- Capture: 27-ui.xml and 28-ui.xml, full node order.
- Reference: Top to bottom: back plus title, hero row, grouped
  card 1 (Manage providers, then Read text in images), card 2
  (Separate plan and execute models, Plan model, Execute model),
  card 3 (Current configuration table plus footnote), card 4
  (Fallbacks). Four card groups, in that order, and nothing else.
- We ship: A flat scroll list in a different order and grouping:
  "Working now" header, local model cards or empty note,
  On-device engine card, then Providers, Fallback routing, and
  Server door slot rows. No grouping matches the reference, and
  the local model content (entry 9) has no place on this screen
  either.
- Fix: Rebuild the screen as the four reference card groups in
  the reference order. Anything not in the reference order above
  comes off this screen.

## C. Add provider sheet (captures 13 and 14, XML only)

The sheet does not exist in our app at all. There is no bottom
sheet, no provider catalog list, and no step flow in
ProvidersActivity or in anything it opens. Every entry in this
section has the same "we ship" fact, stated once here: nothing.
Each fix is the reference shape and text as a Phase 1 providers
labeled slot, except Custom endpoint, which is also the Phase 14
server door entry point. Bounds below are from the XML and give
the layout order: read top to bottom by the first y value.

### 21. Sheet chrome: scrim, drag handle, and close button

- Capture: 13-ui.xml (same in 14-ui.xml).
- Reference: A bottom sheet over a scrim. The scrim area above
  the sheet is a clickable view with content description "Close
  sheet", bounds [0,0][1080,177]. At the top center of the sheet
  is a drag handle, clickable area [477,177][603,304], handle
  itself at [498,235][582,246], content description "Drag
  handle". At the top right is a Close button, clickable bounds
  [944,305][1070,431], icon content description "Close" at
  [975,336][1038,399].
- Fix: Build the sheet as a bottom sheet with all three: tap
  scrim to close, drag handle centered at the top, Close button
  at the top right.

### 22. Sheet title block: Add provider, 1 of 3, subtitle

- Capture: 13-ui.xml (same in 14-ui.xml).
- Reference: Title "Add provider" at [42,321][296,374]. On the
  same line, immediately to its right, a step indicator "1 of 3"
  at [338,330][412,366]. Under the title, subtitle "Pick a
  service or connect your own endpoint" at [42,374][703,413].
  The "1 of 3" proves this is step 1 of a three step flow; steps
  2 and 3 are not in any capture.
- Fix: Title, step indicator on the same line, and subtitle
  verbatim, in that layout. Do not invent steps 2 and 3: the
  sheet ships as a Phase 1 labeled slot at step 1 shape until
  the later steps are captured or specced.

### 23. Sheet search field: Search 303 providers

- Capture: 13-ui.xml (same in 14-ui.xml).
- Reference: A text field (EditText) at [42,462][1038,609] under
  the subtitle, with hint text "Search 303 providers" at
  [179,504][606,567]. The hint starts at x 179, to the right of
  where a search icon sits, so the field carries a leading
  search icon.
- Fix: Add the field with the leading icon and that hint shape.
  The number is catalog data: the hint is "Search " plus the
  live provider count plus " providers", driven by a named
  config value, never a hard coded 303.

### 24. First list row: A2Agent, with New badge

- Capture: 13-ui.xml only (scrolled off the top in 14).
- Reference: The first row under the search field, bounds
  [42,640][1038,788]. An initial letter tile with the letter "A"
  at [106,695][130,734]. Name "A2Agent" at [197,673][340,720].
  A badge "New" on the same line as the name, at
  [374,679][437,715]. Subline "API key required" at
  [197,720][425,756].
- Fix: First row in the list, in this shape: initial tile, name,
  "New" badge beside the name, "API key required" subline. Row
  content comes from the provider catalog data, not literals.

### 25. Second list row: Custom endpoint (the server door entry)

- Capture: 13-ui.xml only (scrolled off the top in 14).
- Reference: The second row, bounds [42,809][1038,957], directly
  under A2Agent and above the Popular header. Name "Custom
  endpoint" at [197,842][486,889]. Subline "Connect any
  compatible API or local server" at [197,889][796,925]. Unlike
  the catalog rows, this row has no initial letter TextView in
  the XML; it carries an icon tile instead.
- Fix: Second row, exact name and subline, icon tile not a
  letter. This row is where a user points the app at their own
  server, so it is the Phase 14 server door slot as well as a
  Phase 1 providers row: endpoint, host, and port behind it are
  named settings, never wired in.

### 26. Popular section: header and first eight rows

- Capture: 13-ui.xml.
- Reference: Section header "Popular" at [42,999][150,1035].
  Under it, eight rows in this exact order, each with an initial
  letter tile, the name, and the subline "API key required":
  1. "O" : OpenRouter, row [42,1056][1038,1204]
  2. "A" : Anthropic, row [42,1225][1038,1373]
  3. "G" : Gemini, row [42,1394][1038,1542]
  4. "O" : OpenAI, row [42,1563][1038,1711]
  5. "O" : OpenAI (Responses), row [42,1732][1038,1880]
  6. "G" : Groq, row [42,1901][1038,2049]
  7. "D" : DeepSeek, row [42,2070][1038,2218]
  8. "T" : Together, row [42,2239][1038,2365], cut off at the
     bottom of capture 13 and seen whole at the top of capture
     14.
  Note "OpenAI" and "OpenAI (Responses)" are two separate rows,
  in that order.
- Fix: Popular section with the header and the eight rows in
  that order, letter tile plus name plus "API key required" on
  every row, all driven by catalog data flagged as popular.

### 27. Popular section, continued: Together, Mistral, Ollama, LM Studio

- Capture: 14-ui.xml. Capture 14 is the same sheet scrolled, so
  its top rows continue the Popular section; the "All providers"
  header does not appear until after LM Studio.
- Reference: Four more rows in this order, same row shape:
  1. "T" : Together, row [42,638][1038,786], subline "API key
     required" (the same Together row as entry 26, item 8).
  2. "M" : Mistral, row [42,807][1038,955], subline "API key
     required".
  3. "O" : Ollama, row [42,976][1038,1124], subline "Runs
     locally without a key" at [197,1056][551,1092].
  4. "LS" : LM Studio, row [42,1145][1038,1293], initial tile
     holds two letters "LS", subline "Runs locally without a
     key" at [197,1225][551,1261].
  The subline changes meaning here: local providers say "Runs
  locally without a key" instead of "API key required".
- Fix: Continue the Popular list with Mistral, Ollama, and LM
  Studio in that order after Together, with the exact sublines
  above. The subline is per provider catalog data (key required
  versus local, no key), not one string for the whole list.

### 28. All providers section: header and alphabetical rows

- Capture: 14-ui.xml.
- Reference: Section header "All providers" at
  [42,1335][217,1371]. Under it, alphabetical rows where the
  subline switches to a model count:
  1. "3" : 302.AI, "134 models", row [42,1392][1038,1540]
  2. "5" : 50X, "1 models", row [42,1561][1038,1709]. The
     reference really says "1 models"; that is a reference bug
     to note, not text to copy blindly into our strings.
  3. "A" : Abacus, "86 models", row [42,1730][1038,1878]
  4. "A" : AbliteratedLLM, "16 models", row
     [42,1899][1038,2047]
  5. "A" : abliteration.ai, "5 models", row
     [42,2068][1038,2216]
  6. "A" : above.dev, "10 models", row [42,2237][1038,2363],
     cut off at the bottom of the capture; the list continues
     past the capture.
  Ordering inside the section is numeric names first, then
  alphabetical, with capital letter names before lower case
  ones in the captured span.
- Fix: Add the "All providers" section after Popular, rows
  sorted as captured, subline showing the catalog model count
  per provider. Counts are catalog data. Do not reproduce the
  "1 models" grammar bug; render the count with correct
  singular and plural handling in our own strings.

### 29. What step 1 does not contain

- Capture: 13-ui.xml and 14-ui.xml, full node lists.
- Reference: Step 1 is a picker only. In both captures there is
  no API key field, no endpoint URL field, no password field, no
  Save, Connect, Continue, or Next button, and no checkbox or
  switch anywhere in the sheet. Picking a row is the only action
  the sheet offers in the captured state.
- Fix: Do not invent fields or buttons for step 1. Any key entry
  or endpoint form belongs to the uncaptured steps 2 and 3 and
  waits for a capture or a spec; until then the sheet stays a
  Phase 1 providers labeled slot with the step 1 shape only.

## Summary

29 drift entries: 10 on the Providers list screen, 10 on the
Models & providers settings screen, 9 on the Add provider sheet.
The root cause is structural: one activity with local model cards
and three phase slot rows is standing in for two distinct
reference screens plus a bottom sheet, none of which it resembles
in title, order, grouping, or text.
