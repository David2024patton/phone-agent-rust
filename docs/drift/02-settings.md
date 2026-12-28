# Drift hunt 02: Settings (AlphaAide v0.10.1, branch phase1-chat-apk)

Analysis only. No code was changed for this doc.

Sources read for this lane:

- Reference captures: `harness-captures/captures/22-settings-main.png`,
  `23-settings-scrolled1.png`, `24-settings-scrolled2.png`,
  `25-settings-scrolled3.png`, `26-settings-bottom.png`,
  `40-dark-settings.png`, and the XML dumps `22-ui.xml` through
  `26-ui.xml` (all under `~/workspace/phone-agent-rust/harness-captures/captures/`).
  All exact text and bounds below are quoted from the XML dumps;
  icon glyphs and colors are read off the PNGs.
- Our code: `app-android/src/net/itak/phoneagent/SettingsActivity.java`
  and `app-android/src/net/itak/phoneagent/GuideActivity.java`,
  plus `UiTheme.java` for colors and sizes, and
  `docs/HARNESS-PLAN.md` for phase support.

Warning on one reference file: `40-dark-settings.png` is NOT a
settings capture. It shows a dark chat screen ("Create a Python
hello world and run it", ANDROIDHARNESS reply, keyboard open).
There is no `40-ui.xml`. So this lane has no dark-mode settings
reference; nothing below uses that file as settings spec, and no
dark settings comparison is possible from the capture set.

## The complete reference list (rebuild target, top to bottom)

Common row geometry in every capture: the row card spans
`[42, y][1038, y + ~190-275]`; the icon tile sits on the LEFT
(roughly x 84 to 195, vertically centered); the title and subtitle
text start at x=237; a chevron view sits on the RIGHT at
`[914, y][1040, y + 126]`. Section headers are blue text at x=84.
Rows inside a section are stacked as one contiguous grouped block.

### Above all sections (22-ui.xml)

| # | Element | Exact text | Notes / bounds |
|---|---------|-----------|----------------|
| 0a | Top bar | Back (content-desc, arrow icon at `[43,176][106,239]`) + "Settings" at `[158,181][316,234]` | No other top bar items |
| 0b | Guide card | Top line: "Your guide, at your pace" `[254,424][900,471]`; Headline: "Learn AndroidHarness" `[95,543][655,616]`; Body: "Friendly, step-by-step guides to everything you can do here." `[95,648][985,748]` | Card `[42,331][1038,801]`, clickable. Light periwinkle fill. Icon tile `[95,384][222,511]`: dark navy rounded square, white open-book glyph. Straight right-arrow at the right end of the top line |
| 0c | Search field | Hint: "Search settings" `[179,896][492,959]` | The field itself is one EditText, `[42,854][1038,1001]`, pill shaped, clickable; magnifier glyph at the left inside (about x 84) |
| 0d | Button | "+ New section" (text "New section" at `[459,1101][700,1154]`, plus sign to its left) | Full width pill `[42,1054][1038,1201]`, light periwinkle fill, centered text, clickable, backed by a Button node |
| 0e | Standalone row (no section header above it) | Title: "Assistant over other apps"; Subtitle: "Ask about any screen without leaving the app you are in" | Card `[42,1254][1038,1476]`. Icon: finger-tap (hand pointer) glyph, pale blue wavy tile |

### Section: "AI & models" (22-ui.xml, 23-ui.xml)

Header `[84,1529][280,1576]`. All icon tiles pale blue.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 1 | Models & providers | Connections, models and fallback routing | Nodes-with-sparkle glyph |
| 2 | Connected accounts | Connect your ChatGPT account | Person in a circle |
| 3 | Local models | Choose and manage models that run on your phone | Chip / CPU |
| 4 | 9Router | Install and manage a local model router | Router / network-nodes glyph |

### Section: "Your assistant" (23-ui.xml)

Header `[84,877][313,924]`. All icon tiles pale PINK (this section
only, plus Device & privacy).

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 5 | Chat settings | Chat instructions, images and startup | Speech bubble |
| 6 | Coding | Agent, tools, workspace and device settings for coding | `< >` code glyph |
| 7 | Memory | Review and manage what the assistant remembers | Brain |
| 8 | Voice & speech | Speech recognition, text-to-speech and voice providers | Microphone |
| 9 | Live Mode | Hands-free voice planning on a fast model | Sound waveform |

### Section: "Integrations" (23-ui.xml, 24-ui.xml)

Header `[84,481][282,528]` in 24-ui.xml. All icon tiles pale blue.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 10 | Web search | Search provider and API credentials | Globe with magnifier |
| 11 | Connected tools | Add and configure MCP servers | Puzzle piece |
| 12 | GitHub | Sign in, import repositories and publish changes | `< >` code glyph |
| 13 | Telegram | Continue chats and edit projects from your paired bot | Paper plane / send arrow |

### Section: "Look & feel" (24-ui.xml)

Header `[84,1444][266,1491]`. All icon tiles pale blue.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 14 | Appearance | Workspace layout, theme and colors | Artist palette |
| 15 | App language | Choose a language or help translate the app | Translate glyph (character over "A") |
| 16 | AH Rumble | Haptic pulses as chats think, call tools and finish | Vibrating phone |

### Section: "Device & privacy" (24-ui.xml, 25-ui.xml)

Header `[84,593][359,640]` in 25-ui.xml. All icon tiles pale PINK.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 17 | Privacy & security | App lock, biometrics and screenshot access | Shield |
| 18 | Background & notifications | Background work, battery and notifications | Bell |
| 19 | Storage | Shared tools, file usage and safe cleanup | Stacked-lines / server stack |

### Section: "Data & sync" (25-ui.xml, 26-ui.xml)

Header `[84,1395][278,1442]` in 25-ui.xml. All icon tiles pale blue.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 20 | Backups | Encrypted settings and chat backups | Download-into-tray / archive box |
| 21 | FTP / SFTP sync | Preview uploads and downloads between a local workspace and a remote folder | Sync arrows with cloud |
| 22 | FTP server | Share a selected workspace with an FTP client | Stacked-lines / server stack |
| 23 | Usage | Token usage, costs and activity over time | Bar chart |

### Section: "Help & about" (26-ui.xml)

Header `[84,1020][298,1067]`. All icon tiles pale blue.

| # | Title | Subtitle | Icon (left tile) |
|---|-------|----------|------------------|
| 24 | Troubleshooting | Check connections, permissions and device tools | Wrench |
| 25 | Provider request log | Capture what is sent to your providers, inspect errors and streaming responses. | Bug (note: subtitle ends with a period, unlike the others) |
| 26 | Setup guide | Revisit the app setup steps | Checklist (ticks with lines) |
| 27 | Updates | Check GitHub Releases for a newer build | Phone with download arrow |
| 28 | About | Version, license, credits and links | "i" in a circle |

Footer: there is none. "About" is the last row; 26-settings-bottom.png
shows only empty space below it. No version line, no footer text.

Totals: 7 section headers, 28 section rows, 1 standalone row,
1 guide card, 1 search field, 1 "New section" button.

## What we ship today (SettingsActivity.java, read in full)

In order: top bar (back text "<" plus "Settings"), guide card,
search row, then three data-driven sections built in
`buildSections()`:

- "AI & models": Models & providers; Connected accounts
  (subtitle "Accounts arrive as connectors land"); Local models;
  Router ("Send each chat to the best available model").
- "Your assistant": Chat settings; Coding; Memory; Voice & speech;
  Live Mode. All five titles and subtitles match the reference
  exactly, in the reference order.
- "App" (a section the reference does not have): Updates
  (subtitle built by `updatesSubtitle()`: "AlphaAide " plus the
  installed versionName, or "Check for a newer AlphaAide");
  Auto pulse; Share debug log.

Matching the reference exactly (no drift): the guide card top line
and body text, the search hint "Search settings", and rows 1, 3,
5, 6, 7, 8, 9 (title, subtitle, section, and order).

## Drift entries

### S01. Guide card headline text differs
- Capture: 22-settings-main.png / 22-ui.xml.
- Reference: headline "Learn AndroidHarness"
  (`[95,543][655,616]`).
- We ship: `SettingsActivity.guideCard()` sets the headline to
  "Learn AlphaAide", and `GuideActivity` uses the same title.
- Fix: set the headline text to "Learn AndroidHarness" to match
  the reference text-for-text. (Flag for the fix lane: the
  AlphaAide rename is deliberate elsewhere in the app; if David
  keeps the rebrand on this one line, this entry closes as a
  deliberate deviation, but as shipped it is not the reference text.)

### S02. Guide card shape, colors, icon tile, and trailing glyph differ
- Capture: 22-settings-main.png / 22-ui.xml.
- Reference: card `[42,331][1038,801]` (about 470 px tall, large
  corner radius), light periwinkle fill, dark navy text. Top row:
  icon tile `[95,384][222,511]` is a dark navy ROUNDED SQUARE with
  a white open-book glyph; the top line ends with a straight
  right-arrow at the right edge.
- We ship: `guideCard()` fills the card with
  `UiTheme.COLOR_USER_BUBBLE` (0xFF2563EB, strong blue), all text
  in white / light blue (`COLOR_ON_ACCENT`, `COLOR_BADGE_TEXT`).
  The icon sits in a 44 dp CIRCLE (`UiTheme.pill`, `COLOR_BADGE_BG`
  0xFF27354D) with the book glyph drawn in `COLOR_TEXT`. The
  trailing glyph is `R.drawable.ic_chev_right`, not a straight
  arrow.
- Fix: rebuild the card to the reference shape: pale periwinkle
  rounded card, dark navy rounded-square icon tile with white book
  glyph, dark text, straight right-arrow on the top line.

### S03. Top bar back control is a text "<", not a back arrow icon
- Capture: all five XML dumps.
- Reference: back control is an arrow icon, content-desc "Back",
  at `[43,176][106,239]`, title "Settings" at x=158.
- We ship: `topBar()` in both SettingsActivity and GuideActivity
  draws a TextView containing the literal string "<".
- Fix: use a real back-arrow icon view with content-desc "Back"
  at the left of the title.

### S04. "New section" button is missing
- Capture: 22-settings-main.png / 22-ui.xml.
- Reference: full-width light periwinkle pill button
  `[42,1054][1038,1201]`, centered "+ New section", between the
  search field and the standalone row.
- We ship: nothing. The class comment in SettingsActivity states
  the omission is deliberate because the app has no user-section
  system.
- Fix: add the button in that position as a labeled slot naming
  its phase: slot, phase per plan (no phase in HARNESS-PLAN.md
  covers user-created settings sections).

### S05. Standalone row "Assistant over other apps" is missing
- Capture: 22-settings-main.png / 22-ui.xml.
- Reference: row with no section header, directly under the
  "New section" button and above "AI & models": title
  "Assistant over other apps", subtitle "Ask about any screen
  without leaving the app you are in", finger-tap icon in a pale
  blue tile on the left, chevron on the right.
- We ship: no such row anywhere in `buildSections()`.
- Fix: add the row in that position as a labeled slot: slot,
  phase per plan (HARNESS-PLAN.md Phase 8 covers the agent seeing
  and acting on the screen, but names no over-other-apps
  assistant row).

### S06. "Connected accounts" subtitle is wrong
- Capture: 22-ui.xml and 23-ui.xml.
- Reference: "Connect your ChatGPT account".
- We ship: subtitle "Accounts arrive as connectors land"
  (SettingsActivity, AI & models section). Title, section, and
  position (row 2) match.
- Fix: change the subtitle to "Connect your ChatGPT account".
  The row's slot body already names Phase 12 (GitHub in Phase 11,
  the rest in Phase 12); only the list text drifts.

### S07. Row 4 is "Router" with the wrong subtitle; reference is "9Router"
- Capture: 22-ui.xml (title only, cut off) and 23-ui.xml (full row).
- Reference: title "9Router", subtitle "Install and manage a
  local model router", router / network-nodes icon.
- We ship: title "Router", subtitle "Send each chat to the best
  available model", `R.drawable.ic_router`, opening a slot that
  describes the Phase 2 provider router. That is a different
  feature wearing the reference row's slot: the reference row is
  about installing a local model router, ours is about routing
  chats between providers.
- Fix: retitle the row to "9Router" with the reference subtitle,
  as a labeled slot: slot, phase per plan (HARNESS-PLAN.md has
  no 9Router or local-router-install phase; the Phase 2 router
  is a separate feature and keeps its own home).

### S08. Missing row: "Web search" (whole "Integrations" section is absent)
- Capture: 23-ui.xml (bottom) and 24-ui.xml.
- Reference: section header "Integrations", then row: title
  "Web search", subtitle "Search provider and API credentials",
  globe-with-magnifier icon, pale blue tile.
- We ship: no "Integrations" section and no "Web search" row.
- Fix: add the "Integrations" section in reference position
  (after "Your assistant") and this row first in it, as a
  labeled slot naming Phase 6 (HARNESS-PLAN.md Phase 6 builds
  web search as a tool; the credentials screen rides with it).

### S09. Missing row: "Connected tools" (the MCP row)
- Capture: 24-settings-scrolled2.png / 24-ui.xml.
- Reference: title "Connected tools", subtitle "Add and
  configure MCP servers", puzzle-piece icon, pale blue tile.
- We ship: no such row.
- Fix: add the row second in "Integrations" as a labeled slot:
  slot, phase per plan (MCP servers are not named in
  HARNESS-PLAN.md).

### S10. Missing row: "GitHub"
- Capture: 24-ui.xml.
- Reference: title "GitHub", subtitle "Sign in, import
  repositories and publish changes", `< >` code icon, pale blue
  tile.
- We ship: no GitHub row in Settings. GitHub is only mentioned
  inside the "Connected accounts" slot text.
- Fix: add the row third in "Integrations" as a labeled slot
  naming Phase 11 (HARNESS-PLAN.md Phase 11 is the GitHub
  connector; SettingsActivity's own slot text already cites it).

### S11. Missing row: "Telegram"
- Capture: 24-ui.xml.
- Reference: title "Telegram", subtitle "Continue chats and edit
  projects from your paired bot", paper-plane icon, pale blue tile.
- We ship: no such row.
- Fix: add the row fourth (last) in "Integrations" as a labeled
  slot: slot, phase per plan (Phase 12 is later connectors one at
  a time in the order David picks; Telegram is not named there).

### S12. Missing row: "Appearance" (whole "Look & feel" section is absent)
- Capture: 24-ui.xml.
- Reference: section header "Look & feel", then row: title
  "Appearance", subtitle "Workspace layout, theme and colors",
  palette icon, pale blue tile.
- We ship: no "Look & feel" section and no "Appearance" row.
- Fix: add the "Look & feel" section in reference position
  (after "Integrations") and this row first in it, as a labeled
  slot: slot, phase per plan.

### S13. Missing row: "App language"
- Capture: 24-ui.xml.
- Reference: title "App language", subtitle "Choose a language
  or help translate the app", translate glyph icon, pale blue tile.
- We ship: no such row.
- Fix: add the row second in "Look & feel" as a labeled slot:
  slot, phase per plan.

### S14. Missing row: "AH Rumble"
- Capture: 24-ui.xml and 25-ui.xml.
- Reference: title "AH Rumble", subtitle "Haptic pulses as chats
  think, call tools and finish", vibrating-phone icon, pale blue
  tile.
- We ship: no such row. (Our "Auto pulse" row in the "App"
  section is a different thing: diagnostic pings, not haptics.
  See S28.)
- Fix: add the row third (last) in "Look & feel" as a labeled
  slot: slot, phase per plan.

### S15. Missing row: "Privacy & security" (whole "Device & privacy" section is absent)
- Capture: 24-ui.xml (title only, cut off) and 25-ui.xml (full row).
- Reference: section header "Device & privacy", then row: title
  "Privacy & security", subtitle "App lock, biometrics and
  screenshot access", shield icon, pale PINK tile.
- We ship: no "Device & privacy" section and no such row.
- Fix: add the "Device & privacy" section in reference position
  (after "Look & feel") and this row first in it, as a labeled
  slot: slot, phase per plan.

### S16. Missing row: "Background & notifications"
- Capture: 25-ui.xml.
- Reference: title "Background & notifications", subtitle
  "Background work, battery and notifications", bell icon, pale
  PINK tile.
- We ship: no such row.
- Fix: add the row second in "Device & privacy" as a labeled
  slot: slot, phase per plan (Phase 8 touches background work and
  a persistent notification, but names no such settings row).

### S17. Missing row: "Storage"
- Capture: 25-ui.xml.
- Reference: title "Storage", subtitle "Shared tools, file usage
  and safe cleanup", stacked-lines icon, pale PINK tile.
- We ship: no such row.
- Fix: add the row third (last) in "Device & privacy" as a
  labeled slot: slot, phase per plan (the Phase 3 storage fit
  gate is about model files, not this row).

### S18. Missing row: "Backups" (whole "Data & sync" section is absent)
- Capture: 25-ui.xml.
- Reference: section header "Data & sync", then row: title
  "Backups", subtitle "Encrypted settings and chat backups",
  download-into-tray icon, pale blue tile.
- We ship: no "Data & sync" section and no such row.
- Fix: add the "Data & sync" section in reference position
  (after "Device & privacy") and this row first in it, as a
  labeled slot: slot, phase per plan.

### S19. Missing row: "FTP / SFTP sync"
- Capture: 25-ui.xml and 26-ui.xml.
- Reference: title "FTP / SFTP sync", subtitle "Preview uploads
  and downloads between a local workspace and a remote folder",
  sync-with-cloud icon, pale blue tile.
- We ship: no such row.
- Fix: add the row second in "Data & sync" as a labeled slot:
  slot, phase per plan.

### S20. Missing row: "FTP server"
- Capture: 25-ui.xml and 26-ui.xml.
- Reference: title "FTP server", subtitle "Share a selected
  workspace with an FTP client", stacked-lines icon, pale blue tile.
- We ship: no such row.
- Fix: add the row third in "Data & sync" as a labeled slot:
  slot, phase per plan.

### S21. Missing row: "Usage"
- Capture: 25-ui.xml (cut off) and 26-ui.xml (full row).
- Reference: title "Usage", subtitle "Token usage, costs and
  activity over time", bar-chart icon, pale blue tile.
- We ship: no such row.
- Fix: add the row fourth (last) in "Data & sync" as a labeled
  slot: slot, phase per plan.

### S22. Missing row: "Troubleshooting" (whole "Help & about" section is absent)
- Capture: 26-settings-bottom.png / 26-ui.xml.
- Reference: section header "Help & about", then row: title
  "Troubleshooting", subtitle "Check connections, permissions
  and device tools", wrench icon, pale blue tile.
- We ship: no "Help & about" section and no such row.
- Fix: add the "Help & about" section in reference position
  (after "Data & sync", last) and this row first in it, as a
  labeled slot: slot, phase per plan.

### S23. Missing row: "Provider request log"
- Capture: 26-ui.xml.
- Reference: title "Provider request log", subtitle "Capture
  what is sent to your providers, inspect errors and streaming
  responses." (with the trailing period), bug icon, pale blue tile.
- We ship: no such row. Our "Share debug log" row (see S29) is a
  different feature in a different section.
- Fix: add the row second in "Help & about" as a labeled slot:
  slot, phase per plan.

### S24. Missing row: "Setup guide"
- Capture: 26-ui.xml.
- Reference: title "Setup guide", subtitle "Revisit the app
  setup steps", checklist icon, pale blue tile.
- We ship: no such row. The setup flow itself exists
  (OnboardingActivity, already reused by the "Local models" row
  in pick-only mode), but Settings has no row that reopens it as
  the setup guide.
- Fix: add the row third in "Help & about" and wire it to the
  existing OnboardingActivity setup flow (real screen, no slot
  or phase needed).

### S25. Missing row: "About" (and no footer substitute)
- Capture: 26-ui.xml.
- Reference: title "About", subtitle "Version, license, credits
  and links", "i"-in-circle icon, pale blue tile. It is the last
  row on the screen; nothing follows it.
- We ship: no "About" row. The app version only appears hidden
  inside the "Updates" row subtitle (see S26).
- Fix: add the row fifth (last) in "Help & about" as a labeled
  slot: slot, phase per plan.

### S26. "Updates" row is in the wrong section, wrong position, with the wrong subtitle
- Capture: 26-ui.xml.
- Reference: "Updates" is row 27 overall: fourth row of
  "Help & about", second from the bottom, subtitle "Check GitHub
  Releases for a newer build", phone-with-download-arrow icon.
- We ship: "Updates" is the FIRST row of our extra "App" section
  (third section on the screen), with `R.drawable.ic_download`
  and a dynamic subtitle from `updatesSubtitle()`: "AlphaAide "
  plus the installed versionName (for example "AlphaAide
  0.10.1"), falling back to "Check for a newer AlphaAide". The
  tap action itself (a real update check) matches the
  reference row's job; only its placement and list text drift.
- Fix: move the row into "Help & about" in reference position
  and set the subtitle to "Check GitHub Releases for a newer
  build". Keep the existing update-check action behind it.

### S27. Extra section: "App" does not exist in the reference
- Capture: all five XML dumps (the complete section set is
  "AI & models", "Your assistant", "Integrations", "Look & feel",
  "Device & privacy", "Data & sync", "Help & about", plus the
  unheaded standalone row).
- Reference: no "App" header anywhere.
- We ship: `buildSections()` adds a third section headed "App"
  holding Updates, Auto pulse, and Share debug log.
- Fix: remove the "App" section. Its rows are disposed of by
  S26 (Updates moves), S28, and S29.

### S28. Extra row: "Auto pulse" does not exist in the reference
- Capture: all five XML dumps.
- Reference: no row titled "Auto pulse" and no telemetry or
  diagnostic-ping row anywhere in the list.
- We ship: row in "App": title "Auto pulse", subtitle "Small
  diagnostic pings to our own collector. Never chat content.",
  `R.drawable.ic_privacy_pulse`, and it is the one row built
  WITHOUT the right chevron: `buildRow()` swaps the chevron for
  live "ON" / "OFF" state text (`isPulse`).
- Fix: remove the row from the settings list to match the
  reference. (The pulse switch itself is a standing product rule;
  if it must stay reachable, it needs a home the reference
  supports, for example inside a reference row's screen, not as
  an extra list row. Flagged for David's call in the fix lane.)

### S29. Extra row: "Share debug log" does not exist in the reference
- Capture: all five XML dumps.
- Reference: no "Share debug log" row. The nearest reference rows
  are "Troubleshooting" and "Provider request log" (S22, S23),
  which are different titles, subtitles, and jobs.
- We ship: row in "App": title "Share debug log", subtitle "Send
  the on-device diagnostic log", `R.drawable.ic_file`, action
  `DiagShare.share(...)`.
- Fix: remove the row from the settings list. The share action
  can live inside the "Troubleshooting" slot screen once that
  row exists; it is not a list row in the reference.

### S30. Search cannot match section headers, and there is no filtered-state reference to check against
- Capture: 22-ui.xml only. The reference shows the search field
  (one EditText, hint "Search settings"); no capture shows the
  list while a query is typed, so reference filtering behavior
  beyond the field's existence cannot be verified from this
  capture set.
- We ship: `searchRow()` rebuilds the list on every keystroke.
  `RowData.matches()` tests ONLY the row title and subtitle
  (case-insensitive substring, query trimmed). Section header
  text is never matched, so searching "Integrations",
  "Look & feel", "Data & sync", or "Help & about" would return
  nothing even after those sections are added; searching a
  header hides the whole section unless a row text also matches.
  The guide card and search field sit outside `listHost` and are
  never filtered, which does match their fixed position in the
  reference.
- Fix: include the section header in the match test (a header
  match keeps all of that section's rows), then re-check the
  behavior against a live reference if one becomes available;
  the static captures cannot settle it further.

### S31. Row icon tiles are one uniform style; the reference colors tiles by section and uses blob shapes
- Capture: 22 through 26 PNGs.
- Reference: every row's left tile is an irregular wavy / blob
  shape (not a rounded rectangle), and its fill is pale PINK for
  "Your assistant" and "Device & privacy" rows and pale blue for
  every other section. Glyphs are dark navy. The rows of a
  section sit in one contiguous grouped block.
- We ship: `buildRow()` gives every row the same tile: a
  12 dp-radius rounded rectangle filled `COLOR_TILE_BG`
  (0xFF2563EB, solid blue) with a white glyph
  (`COLOR_ON_ACCENT`), and every row is its own separate rounded
  card (`COLOR_SURFACE`, radius 16) with a gap under it. The
  section header is bold badge-blue small text; the reference
  header is regular-weight blue text at x=84 with the group
  block under it.
- Fix: give tiles the reference blob shape, color them by
  section (pink for Your assistant and Device & privacy, pale
  blue otherwise) with dark glyphs, and lay each section's rows
  out as one grouped block.

### S32. Reference captures are a light theme; we ship a dark-only palette
- Capture: 22 through 26 PNGs (light background, dark text, pale
  grey row blocks, blue section headers). As noted at the top,
  `40-dark-settings.png` is a chat capture, not settings, so it
  provides no dark settings spec.
- We ship: `UiTheme` is a single hard-coded dark palette
  ("Palette: dark slate, one blue accent"): `COLOR_BG`
  0xFF0E1116, `COLOR_SURFACE` 0xFF1A1F27, white text. There is
  no light variant for the settings screen to use, and the
  "Appearance" row that would hold a theme choice is missing
  (S12).
- Fix: the fix lane cannot match captures 22 to 26 with the
  current palette. Either build the settings screen in the
  reference light palette, or record the dark face as a
  deliberate deviation with David's sign-off. Do not cite
  40-dark-settings.png as approval: it does not show settings.

## Count

32 drift entries: S01 to S32.

Breakdown: 19 missing rows (S05, S08 to S25) plus 1 missing
button (S04), 5 whole missing sections (Integrations,
Look & feel, Device & privacy, Data & sync, Help & about,
folded into S08, S12, S15, S18, S22), 2 wrong list texts on
present rows (S06, S07), 1 misplaced row (S26), 1 extra section
plus 2 extra rows (S27 to S29), and 6 shape / behavior entries
(S01 to S03, S30 to S32). Total: 19 + 1 + 2 + 1 + 3 + 6 = 32.
