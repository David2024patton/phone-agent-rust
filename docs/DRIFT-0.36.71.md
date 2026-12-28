# DRIFT 0.36.71: Model visibility (KG10)

## What shipped

Parity item KG10, "Model visibility: hiding models from
the picker", is CLOSED in this branch. The ledger count
moves 55 to 54 on this branch's base (the base holds 55
OPEN rows at 0.36.51 and the landed tree holds 54, the
KG10 row alone differing); the coordinator recomputes at
landing in release order.

The original AndroidHarness shape, read from
data/ModelVisibility.kt, ui/settings/ModelVisibilitySheet.kt,
llm/ProviderModelSearch.kt, and the picker and providers
surfaces that consume them:

- ModelVisibilityState.selected is a per provider
  allowlist: provider id to the set of model ids shown.
  A provider with no entry is uncustomized and shows its
  whole catalog. An empty set hides every model for that
  provider. Once a provider is customized, a newly
  discovered model stays hidden until the user shows it,
  and a model temporarily missing from a catalog fetch is
  not forgotten. Identical model ids under different
  providers are independent.
- The Manage models sheet edits a draft: provider chips,
  a search scoped to the current provider, checkbox rows,
  a selected count, select-or-clear over the search
  results, and Save commits every edited provider.
  Searching and switching providers never discard checks.
- The picker filters hidden models out of All, Favourites,
  and Recent (ProviderModelSearch.results takes the
  visibility state), retry choices exclude them too, and
  the providers surfaces show the visible count per
  provider.
- The state is a device local presentation preference:
  "They never change a chat's saved selection." The
  sheet's own note says it in full: "Existing chats keep
  their model. New catalog entries stay hidden after you
  customize a list."

Ours:

- core/01-config/src/model_visibility.rs (new module):
  ModelVisibilityState with the original's exact rules
  (includes, selection, save, without, encode, decode
  with the uncustomized fallback on unreadable data,
  visible_count, visible_only), plus the Settings face
  (model_visible honoring the master switch, per provider
  save and remove, and ensure_model_visible for the
  custom model add path). Six unit tests port the
  original's three ModelVisibilityStateTest cases and add
  the bad-data, filter, and settings round trip cases.
- Settings (core/01-config, all named, nothing hard
  coded): the state itself as model_visibility_selected
  (provider id to visible model ids, written one provider
  at a time, surviving restart in the settings file),
  model_visibility_enabled (on), and the sheet's words as
  settings: model_visibility_title ("Manage models"),
  model_visibility_subtitle, model_visibility_note (the
  original's note verbatim), model_visibility_save_label,
  model_visibility_search_label,
  model_visibility_empty_label, and
  model_visibility_local_label ("On this phone").
- JNI (app-core model_visibility_jni.rs, Core natives):
  nativeModelVisibilityJson (labels, switch, and sets),
  nativeModelVisibilitySave (one provider's set as a JSON
  array), nativeModelVisibilityRemove, and
  nativeModelVisibilityEnsure. Every edit persists the
  settings file and diag logs counts only; the telemetry
  event names (model_visibility_saved,
  model_visibility_removed) live in the core module and
  ride the same diag channel that feeds the Beacon
  collector, never a provider id or a model id.
- Shell: ModelVisibility.java is the snapshot face over
  the Core wires (a failed read answers uncustomized, so
  a read failure never hides a model).
  ModelVisibilitySheet.java is the draft editor in the
  original's shape: provider chips (the on-device list
  first under the local provider id ModelScope already
  uses, then each configured provider), provider scoped
  search, checkbox rows with the original's "Show NAME in
  quick selection" descriptions, the X/Y selected count,
  Select or Clear over the search results, the note, and
  Save committing every edited provider plus the open one.
  A saved id with no fetched row still lists by id, so a
  temporarily missing model can be unchecked, not just
  remembered.
- The picker (ModelPickerSheet): the visibility filter
  runs first inside applyFilters, the one filter path
  every list funnels through, so hidden models lose their
  rows in the local list, the remote provider sections,
  Recent, and Favourites, and the count line follows.
  Catalog search hits that map to a configured provider
  hiding that model are skipped too. The Edit list button
  opens the real Manage models sheet above the picker (it
  was a Phase 1 slot page); on Save the picker reloads
  the snapshot and rebuilds. Adding a custom model joins
  it to its provider's visible set when that provider is
  customized, as the original's add path does.
- Models and providers gains a Manage models row in the
  grouped card; it fetches each enabled provider's list
  first (a failed fetch leaves that provider's section
  holding its saved ids only) and opens the same sheet.

Stored selection handling, the honest part: hiding a
model never clears, rewrites, or re-points any stored
selection. The global active selection, a per chat
override, a Pal's model pick, and the dual planning picks
all keep naming the hidden model, and runs on it keep
working, because visibility is presentation only, exactly
the original's law ("Existing chats keep their model").
What changes is only the picker lists: the hidden model
has no row to tap. The current model's entry still
resolves for the hosts outside the row list (the chat
header, the current configuration card), so nothing
pretends the selection moved. Unhiding restores the row
with the selection exactly as it was.

## Deliberate differences from the original

- Storage: the original keeps the state in a device
  local SharedPreferences file; ours keeps it in the
  settings file beside the other named settings, so a
  dashboard can read it. The rule and the words are the
  original's; only the drawer differs.
- The original's picker has two browsing exceptions ours
  does not copy: its search and its Show all toggle
  surface hidden models again (tagged Hidden). The task
  for this item is that hidden models are absent from
  the picker everywhere it appears, so ours filters in
  search too and has no show-all bypass; the Manage
  models sheet is the one place a hidden model can be
  seen and unhidden. Ours' own pre-existing "Show all"
  count line toggle is a different control (it expands
  the five row preview) and is untouched.
- The original's sheet has a per provider catalog
  refresh button; ours' sheet edits the lists the caller
  already holds (the picker's fetched lists, or a fresh
  fetch per provider from Models and providers) and has
  no refresh button. The picker's own refresh button
  still re-reads the local catalog.
- Local on-device models are a visibility provider in
  ours (the "local" id, the word ModelScope uses), so a
  downloaded model can be hidden from the picker without
  deleting its file. The original's local catalog is a
  separate surface from its provider visibility.

## Gates

- cargo test --workspace: server run on ubuntu-server
  against a hash-verified identical tree (cargo 1.95.0),
  exit 0, 1697 passed, 0 failed, 2 ignored, including the 6
  new model_visibility tests. The first server attempt was
  killed by the host under campaign load (exit 143, zero
  test results produced, an environment kill, not a test
  failure) and the rerun is the gate of record. Local
  cargo test -p pa-config: 41 passed, 0 failed.
- cargo clippy --workspace --all-targets: server run, exit
  0. One warning: a pre-existing unused import in
  app-core (summary_request_messages), outside this lane.
  No warning names the new code.
- cargo fmt --check: server run, exit 0.
- Full-tree javac (JDK 17, UTF-8, same flags as 0.36.51):
  exit 0, 402 classes, 8 warnings, all pre-existing kinds.
  Log read directly:
  ~/workspace/phone-agent-rust/scratch/javac-0.36.71.log.
- Server release build on ubuntu-server: APK 142,178,640
  bytes, sha256
  a12be1ba777783ec8ebc05142c759d764fdaa41716ad4a6e1aebff42e9ecb0ea,
  versionCode 114, versionName 0.36.71, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  (unchanged), all 8 native libraries present, readelf
  sweep clean (every NEEDED entry is inside the APK or is
  libm, libdl, or libc).

## Proof (emulator harness71, port 5974, ubuntu-server)

Emulator proof on the lane's own AVD clone harness71 on
ubuntu-server, port 5974 (verified free before use; the
server never rebooted during this lane, uptime continuous
at every check, and the AVD instance and install were
re-verified after the clone was restarted with a data
wipe). dumpsys package net.itak.phoneagent read
versionCode=114 and versionName=0.36.71 before any capture.
Onboarding was completed with skips (no model downloaded,
no provider), then:

- Capture 71-1: the picker baseline lists 3 on-device
  models (Lightweight, Balanced, Powerful) with the
  "3 models · Show all" count and the Edit list button.
- Capture 71-2: Edit list opens the Manage models sheet:
  "On this phone" chip, "3/3 selected", the three rows with
  their file names, the note, and Save selection.
- Capture 71-3: unchecking Balanced drops the sheet count
  to "2/3 selected" and flips the bulk toggle to
  "Select 3".
- Capture 71-4: after Save selection the picker is back
  with "2 models" and only Lightweight and Powerful;
  Balanced has no row anywhere in the picker.
- Capture 71-5: reopening Edit list, re-checking Balanced,
  and saving restores the picker to "3 models" with
  Balanced present again.

Captures live in app-captures/captures/71-1 through 71-5.

## Honest gaps

- Remote provider rows on the emulator: the clone has no
  provider configured with a reachable door, so the
  remote half of the proof rides the same filter path on
  unit evidence plus the local list proof; the remote
  sections and the local list share applyFilters, and the
  sheet's remote sections render from the same draft
  code as the local one. David's phone, with a real
  provider connected, is the end test for hiding a remote
  model and seeing its row gone.
- The retry-with-another-model surface that also excludes
  hidden models in the original is KG3, still open and
  not built; there is no retry picker here to filter yet.
