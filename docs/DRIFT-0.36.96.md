# DRIFT 0.36.96: Settings search depth (KG40)

## What shipped

Parity item KG40, "Settings search depth: ours filters
rows by title and subtitle; the original opens the
page, expands the section, and highlights the anchor",
is CLOSED in this branch. The ledger count moves 55 to
54 on this branch's base (the base holds 55 OPEN rows;
this tree holds 54, the KG40 row alone differing).

The original AndroidHarness shape, read from
app/src/main/java/com/androidharness/app/ui/settings/
(SettingsNavigation.kt, SettingsSearchCatalog.kt,
SettingsHome.kt, SettingsScreen.kt, SettingsAnchor.kt,
AgentSettingsCatalog.kt):

- Every searchable thing is a SettingsSearchEntry:
  title, description, page, keywords, a primary flag for
  page entries, an anchor for control entries (the
  string resource the control itself renders, so the
  entry and the control can never drift apart), and a
  within list naming the collapsed sections that hold
  the control, outermost first. The full index is every
  page plus every control inside one.
- A result row shows the control's title and, for a
  control, its path: page title, then the within
  titles, joined with a separator. Tapping a result
  calls onOpen(page, anchor).
- The page opens with highlight set to the anchor. A
  scope provides the highlight, the reveal set
  (settingsRevealFor looks the anchor up and returns
  its within set), and the page scroller to everything
  below. Any disclosure section whose title is in the
  reveal set opens by itself.
- The matching anchor waits until its position settles
  (up to about 1,200 ms, three still frames), scrolls
  so it sits 72 dp below the viewport top, and tints
  with the accent container color at 0.55 alpha. The
  screen clears the highlight 2,600 ms after opening.

Ours before this release: SettingsActivity's search
rebuilt the top-level list per keystroke and
RowData.matches tested title and subtitle only (a
section header match kept the section, from an earlier
sweep). A chosen row simply ran its action. No
destination, anchor, reveal, scroll, or highlight
existed anywhere, and nothing inside a settings page
was searchable at all.

Ours now, three new tiny Java modules beside the
settings surfaces, one search path, no second
navigator:

- SettingsDestination.java: one search entry as data
  (title, subtitle, page key, page title, anchor,
  within list, primary flag), the result path built the
  original's way for control entries, and the one place
  page keys resolve to Activities. Page entries built
  from a Settings row carry the row's own tap action, so
  what a tap does never changes; control entries open
  by page key with the anchor and within extras.
- SettingsSearchIndex.java: the index and its config.
  Page entries are handed over from SettingsActivity's
  own section data, read off each row as built. Tool
  control entries are derived from the three tool
  settings sheets the core hands over (chat tools,
  workspace tools, settings tools: the same JSON
  ToolsActivity renders), each tool's title becoming a
  control entry anchored on that title inside its
  family group, plus the Web reading group entry.
  Voice control entries are declared by VoiceActivity in
  SEARCH_ENTRIES beside its cards, from the labels its
  rows render. Matching is the list's own trimmed,
  case-insensitive substring widened to title,
  description, page title, and within labels; a page
  entry steps aside when one of its own controls
  matched, the original's rule.
- SettingsAnchorLand.java: the landing. It reads the
  anchor and within extras, un-hides every hidden
  ancestor of each within section and of the anchor
  (the expansion step), retries while the anchor's
  position settles (pages that rebuild on resume
  replace their rows; VoiceActivity re-arms the landing
  once after its resume refresh), scrolls the page's
  ScrollView so the anchor row sits at the named
  margin, tints the row with the accent at the named
  alpha, and restores its background after the named
  duration. Wired into ToolsActivity and VoiceActivity
  in this release.

Settings (core/01-config, all named, nothing hard
coded): settings_search_enabled (default on, the named
opt-out; off restores the old title and subtitle filter
exactly), settings_search_highlight_ms (2,600, the
original's clear delay), settings_search_scroll_margin_dp
(72, the original's margin),
settings_search_highlight_alpha_percent (55, the
original's 0.55 tint), settings_search_settle_attempts
(8, spread over a window like the original's settle
wait). The values reach Java through one new JNI reply,
nativeSettingsSearchConfigJson
(app-core/src/settings_search_jni.rs), which carries
numbers and the switch only.

Debugging, linting, telemetry from birth: the new Rust
module carries unit tests pinning the config JSON to
the named settings; the config defaults carry a test
in 01-config. Diagnostics name events and counts only
("settings search: index built, N entries", "N
results", "landing started", "landed", "anchor not
found", "result chosen"); pulses carry the event names
settings_search_open, settings_search_landing,
settings_search_landed, settings_search_miss. The
query text and the anchor label are user-facing
content and never ride the diag or pulse channels.

## Deliberate differences

- Anchors match by rendered label text, not by string
  resource id. The original has both anchor forms; its
  text-matched overload exists for shared rows that only
  know their rendered label. Our Java surfaces have no
  resource ids for labels, so the text form is the only
  form here. The no-drift property is kept where the
  data allows: tool anchors are the titles in the one
  JSON both the index and the page read, and Voice
  anchors are declared beside the rows that render the
  same strings.
- Our settings pages have no collapsed disclosure
  sections (checked across the settings Activities: no
  section hides its content behind a tap). The reveal
  step therefore un-hides hidden ancestors, the same
  contract, and is otherwise a no-op: the section
  holding the anchor is always expanded in our tree,
  and the landing brings it into view with the anchor.
  If a future page gains a collapsed section, the
  within list and the un-hide step already cover it.
- The deep catalog covers the tool families and the
  Voice page in this release. Other settings pages are
  page entries (they open at their top, as before)
  until their own control entries are declared beside
  their rows; the index takes declared entries from any
  page through the same door.
- In search results, the Updates and Auto pulse rows
  render as plain result rows (their live state views
  stay on the full list); their tap actions are the
  rows' own, unchanged.

## Gates

Gate of record: the server run on the hash-verified
identical tree (git archive of ad25a5d, tar sha256
a8256eeb9656d0e53d7b620706fec3de3ebeba46f091c4feb44a4f844014478a, extracted at
/mnt/alphaflux-data/lulu/build-0.36.96-tree):

- cargo test --workspace: 1,702 passed, 0 failed,
  110 suites, exit 0.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- Full-tree javac: exit 0, 399 classes, log read
  directly.

The local run on this VM could not finish: its test
build died inside the libsqlite3-sys C compile with
"No space left on device" on the 512 MB /tmp tmpfs
(exit 101), an environment failure, not a code
failure. A local full-tree javac run on its own
passed first (exit 0, 399 classes).

## Server build

Release build on the server from the same tree
(build-0.36.96.sh, exit 0):

- APK: 142,117,200 bytes, under the 146,800,640 cap.
- APK sha256:
  9cb5bad6818483c9ba4475edbeaadf6fb427ecf5df68258dcfe0fc3ea2d32abd.
- Signer SHA-256 unchanged:
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d.
- Native sweep: 8 libraries under lib/arm64-v8a,
  readelf clean on every one, TEXTREL count 0 on
  every one.
- Strings sweep: zero hits for AndroidHarness and
  zero hits for Sanuu7 in classes.dex and in every
  native library.

## Proof

Emulator harness96 on ubuntu-server (adb port 6224),
the server-built APK installed over the cloned AVD;
dumpsys verified versionCode 139, versionName
0.36.96 before any capture. Captures in
docs/proof-0.36.96/:

- 96-01-search-tools.png: Settings search for
  "Set an alarm" (a chat tool that lives only inside
  the Tools page) returns one deep result showing the
  path "Chat tools › Chat tools · Set an alarm on
  the phone clock." Diag read "settings search: 1
  results".
- 96-02-landing-tools.png: choosing the result opens
  ToolsActivity scrolled deep into the Chat tools
  card with the "Set an alarm" row tinted with the
  accent highlight. Diag read "result chosen",
  "landing started", "landed".
- 96-03-search-voice.png: search for "em dashes"
  returns the Voice control "No em dashes in
  replies" with the path "Voice & speech › Output
  rules · Keep em dashes out of spoken and written
  replies".
- 96-04-landing-voice.png: choosing it opens
  VoiceActivity scrolled to the "No em dashes in
  replies" row with the highlight tint on it. Diag
  read "landed".

PHONE-PROOF remainder, for the end test on David's
phone: the landing on a real device at phone
resolution and density (the margin and tint are
density-independent values, but only the phone
proves the feel), and the Voice page landing after
a cold start, where the resume refresh rebuilds the
rows and the re-armed landing has to catch the new
row. Steps: install the 0.36.96 APK, open Settings,
search "Set an alarm", tap the result, and confirm
the Tools page opens already scrolled with the
"Set an alarm" row tinted for about two and a half
seconds; then search "em dashes", tap the result,
and confirm the Voice page opens scrolled to
"No em dashes in replies", tinted the same way.
