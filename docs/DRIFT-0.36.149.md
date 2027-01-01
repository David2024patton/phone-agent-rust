# DRIFT 0.36.149: the settings menu in the Gemini shape

David's order (2027-01-01): "I want our settings menu
to look like Gemini." His reference was the Google
Gemini app's Settings screen: grouped rounded cards,
one card per section, a muted section heading above
each card, and inside a card one row per item with a
drawn icon at the left, a plain label, hairline
separators between rows, and at the right a switch, a
chevron, or the current value in muted text.

This release rebuilds only the menu's presentation
and grouping. No setting's storage, key, default, or
behavior changed; no setting was added or removed;
every row keeps the exact action it had. The
sub-pages the menu opens keep their current shape.

## What landed

- SettingsModule.java: the menu renders from the same
  registry (the sections and rows were already data).
  Each section is now one rounded card
  (SettingsPalette COLOR_GROUP on GROUP_RADIUS) under
  a muted heading in the note size and muted color.
  Rows inside a card carry zero card padding; each row
  keeps its own UiTheme padding, so the card reads as
  one surface with hairlines between rows, the way
  the Gemini screen reads.
- Hairlines: a new hairline() row divider in
  COLOR_HAIRLINE, one pixel, inset from the left by
  HAIRLINE_LEFT so it starts past the icon, matching
  the reference. Hairlines appear between rows inside
  section cards and between search results.
- Icons: the colored blob tiles are gone from the
  menu. Every row now leads with its drawn glyph in
  the plain text color (new rowIcon()), the same icon
  language the rest of the app draws. Rows that had no
  glyph keep having none; nothing mixes styles. The
  blob tiles remain in the palette because the
  sign-in list still uses them; that screen is a
  sub-page and out of this release's scope.
- Switch rows: the Auto pulse row and the Reopen last
  conversation row now carry a real Switch widget at
  the right, showing the live state, instead of a
  state word. The switch itself is not clickable or
  focusable; the row keeps the tap and flips the
  switch, so the control does exactly what it did
  before, only drawn the Gemini way.
- Picker rows: the Installation method row is now a
  picker row. Its subtitle says what it does ("How
  updates are installed on this phone") and the
  current choice (for example "Automatic") shows in
  muted text at the right with a chevron, the Theme
  row shape from the reference. RowData gained a
  picker value, and the settings search matches the
  value text too, so searching "Automatic" finds the
  row. That search match needed a second commit: the
  row's subtitle used to BE the value, so the deep
  search index (built from titles and subtitles)
  carried it; the first cut of this release moved the
  value out of the subtitle and the index lost it.
  The emulator proof caught the miss ("automatic"
  found nothing); the index entry for a picker row
  now carries the value beside its subtitle, in both
  search paths.
- SettingsPalette.java: COLOR_HAIRLINE added;
  SECTION_HEAD_TOP and SECTION_HEAD_BOTTOM give the
  headings their breathing room; HAIRLINE_LEFT names
  the divider inset. The old pink heading color
  (COLOR_HEADER) is removed; its only use was the old
  heading style. Section names, grouping, and order
  were already named data in the module and did not
  change: the standalone card at the top (no heading),
  AI & models, Your assistant, Integrations,
  Look & feel, Device & privacy, Data & sync,
  Help & about, and the user's own sections under
  Your sections when they have made any.

## Side by side with the reference

Matched:
- Grouped rounded cards, one per section, muted
  heading above each card.
- Row shape: drawn icon left, plain label, right-side
  control.
- Hairline separators between rows inside a card,
  inset past the icon.
- Switches drawn as switches for on/off settings.
- Chevron rows for anything that opens a page.
- Picker rows showing the current value in muted
  text at the right (Installation method reads like
  their Theme row).
- Calm density: the card surface is quieter than the
  screen behind it, rows keep generous height from
  the existing theme padding.

Deliberately not matched:
- Their account card at the top (avatar, name, email,
  Manage your Google Account). Alpha83 has no account
  card on this menu; sign-in lives on its own rows
  under Integrations, unchanged.
- Their exact colors and typeface. The menu uses this
  app's own theme surfaces and text sizes, tuned to
  the same calm density, per the brief.
- Sub-page shapes. Gemini restyles its sub-pages too;
  this release changes the menu only, per the brief.

## Remainders

- Sub-pages that are plain row lists (the sign-in
  list, the per-provider screens, the tool family
  screens) could take the same card and hairline
  treatment later. Named here, not built, per scope.
- The only two menu rows that carried an on/off state
  word were the two converted to switches above. The
  Updates row keeps its live status line and progress
  bar under its label; that is the updater's own
  surface, unchanged.

## Proof

- Gates on ubuntu-server: fmt exit 0, clippy exit 0,
  cargo test --workspace 2,842 passed / 0 failed /
  2 ignored (unchanged from 0.36.142; this release
  touches no Rust), javac exit 0 with 642 classes,
  all 13 standalone Java suites exit 0.
- Emulator captures in app-captures/captures-0.36.149/:
  the rebuilt menu top to bottom in a scroll series,
  the Installation method picker row showing its
  current value, a switch flipped and persisted
  across a relaunch, a chevron row opening its page
  and coming back, and the settings search finding a
  setting by name.

## Rebase onto 0.36.146 (landing, 2027-01-01)

This branch was built on 0.36.142. Landing rebased it
onto main 79272bb (0.36.146 records), across .143,
.144, .145 and .146. Two conflicts in shape, one in
fact:

- VERSION: main sat at 137 / 0.36.146; this branch
  keeps its own 140 / 0.36.149.
- SettingsModule.java auto-merged with no manual
  resolution, and the merge is the correct union:
  this release's menu shape (grouped cards, hairlines,
  rowIcon, real Switches, picker rows with the value
  in the deep-search index) governs the screen, and
  0.36.146's updater row survives inside it intact.
  The Updates row's bar is 0.36.146's PercentBar, not
  the old ProgressBar: the field type, the PercentBar
  construction with its "percent rides on the bar
  itself (0.36.146)" comment, and refreshUpdatesRow's
  setFraction / setPercent calls all carried through
  the merge unchanged, verified line by line against
  main's version. The verifying phase keeps its
  indeterminate bar, as on main. No hand adaptation
  was needed beyond the VERSION pick; nothing in
  .143, .144 or .145 touched this menu's rows.
