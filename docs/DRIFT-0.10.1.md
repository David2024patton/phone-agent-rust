# Drift list: v0.10.1 against the AndroidHarness captures

Superseded in part by docs/DRIFT-0.10.2.md, which records
what completion stage one closed from this file's open
lists and what remains open, with owners.

Source of truth: the 39 emulator captures and uiautomator XML
dumps in the harness-captures set (AndroidHarness v4.1). Each
lane compared one screen group against the actual v0.10.0 code
and wrote one entry per difference: capture file, what the
reference shows, what we shipped, the fix.

Full per-entry lists (the committed drift list):

- drift/01-context.md: Context & limits, 23 entries
- drift/02-settings.md: Settings, 32 entries
- drift/03-home.md: Home and drawer, 23 entries
- drift/04-providers.md: Providers, Models & providers,
  Add provider sheet, 29 entries
- drift/05-local-models.md: Local models, 27 entries
- drift/06-chat-run.md: Chat run rendering, 20 entries
- drift/07-sheets.md: Sheets, model picker, popups, menus,
  47 entries
- drift/08-first-run.md: First run and first chat home,
  19 entries

Total: 220 entries. Outcome: 169 fixed, 16 partially fixed,
12 closed by design (deliberate deviations, not-drift rulings,
and reference-only items marked do not copy), 14 deferred
because no placeholder surface existed for them, 5 referred to
the home lane's own entries, 1 not applicable, and 3 not fixed.
The not fixed, partial, and deferred items are listed below
with their reasons. Nothing in this pass fakes a feature:
wired-real versus labeled-slot honesty is unchanged from
0.10.0.

## Coordinator decisions made during integration

- Settings colors: captures 22 to 26 are light theme, so they
  supplied structure, text, and ordering. The screen ships
  dark, following the dark capture set and David's phone,
  through the named values in SettingsPalette. Capture 40 is
  not a settings capture (it is a dark chat screen) and was
  not used as settings spec.
- Model picker tabs: the emulator capture shows only
  "All models", but David's phone captures of the same app
  show All models / Recent / Favourites, and ours are real
  working features. All three tabs stay (entry C8, resolved
  as not drift).
- Settings rows "Auto pulse" and "Share debug log" stay
  reachable (the pulse opt-out is a standing product rule),
  placed in Device & privacy and Help & about (S28, S29).
- The Add provider search hint reads our real catalog count
  ("Search 20 providers"), computed from ProviderCatalog,
  not the reference's 303 (entry 23, by design).
- Home primary icon: the existing ic_plan glyph already draws
  the list-plus-pencil the reference uses, so no ic_compose
  was added. New glyphs drawn this pass: ic_chev_up,
  ic_refresh, ic_wrench.

## Not fixed, with reasons

- Context entry 16: the second Session Tokens card row is
  cut off in both captures; its labels are unverified and
  were not invented. Only the verified first row ships.
- Home entries 1 and 2: the drawer and the 07 workspace
  surface behind it do not exist in the app yet. Bolting a
  panel onto the current full-screen column would fake the
  structure. Both wait for the pass that builds the 07
  surface.
- Home entry 16: the "N files changed" Tools subtitle state.
  No files-changed data source exists in the app; printing a
  count would be invented data. The subtitle has a single
  source ready to bind when a workspace store lands.

## Partially fixed, with reasons

- Context entry 4: the tabbed sheet ships with Usage built
  to spec and Limits carrying our real numbers. The Context
  and Recovery tab contents are not in the capture set, so
  those tabs are honest labeled slots naming the provider
  phases instead of invented reference text.
- Settings S31: the blob icon tile is approximated with
  asymmetric corner radii; Android GradientDrawable cannot
  draw the reference's freeform blob. Exact geometry needs a
  custom drawn view or a bitmap asset.
- Home entries 3, 10, 14, 17, 23: header collapse control
  omitted (no drawer to close; it would be a fake control),
  archive is shaped but opens the Phase 4 slot (ChatStore has
  no archive support), chat rows lack the selected fill
  (no open-chat state exists), card tiles are rounded not
  scalloped, and door pinning waits on the drawer pass.
- Local models entry 10: "From link" and "Import file" are
  labeled slots. Wiring them for real needs a catalog-side
  decision, because an imported file would be invisible to
  the Rust catalog and the chat picker today.
- Local models entry 15: the device subtitle omits a chip
  class. No real source for chip class exists in our data;
  it was omitted rather than guessed.
- Sheets A6: the Schedule row's state with text in the
  composer has no captured reference state; the row shows
  the verified "Write a message first" state and stays
  disabled.
- Picker C4: the search field corner radius uses the
  existing RADIUS_CARD constant; no separate picker radius
  was sampled.
- Chat entry 12: replies are plain full-width text with the
  app label, but inline code chips and the bordered code
  block card are not rendered; the live reply path has no
  code parser, and building one is a new feature, not a
  restyle.
- Chat entry 13: the status strip moved above the composer
  and hides when idle, but the "Waiting for your approval"
  wording was not added; no approval state exists in live
  chat.
- Chat entry 16: the second pill row renders only the
  measured duration pill. The bridge reports no token count,
  no tokens per second, and no cache figure, so no speed or
  cache pill is shown.

## Deferred: slot visual language with no placeholder yet

Fourteen entries in drift/06-chat-run.md (approval cards,
Thoughts rows, tool rows, Work summary, Verification card,
edited-files row, running cache pill, the /btw tip card, and
the terminal slot shape) describe agent-run surfaces that
0.10.0 does not render anywhere, not even as placeholders.
Per the pass rules, their visual language lands when the
Phase 5, 6, and 7 features that own those surfaces are
built, not before. The drift entries stand as the spec for
those builds.
