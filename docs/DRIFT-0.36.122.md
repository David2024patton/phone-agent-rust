# DRIFT 0.36.122: home-header model entry resolution

The 0.36.115 follow-up. That release shipped the shared pill
label rule and recorded one PHONE-PROOF remainder: the API
pill on the HOME header could not be shown, because
HomeActivity resolved the entry its pill names locally only.
This release fixes the home header's entry resolution. The
label rule itself, per-reply ServedStamps, and the picker
card are untouched.

## The defect, as verified on the base

- HomeActivity.currentModelEntry read the model_file
  preference against the local catalog list
  (ModelCatalog.load) and fell back to the first downloaded
  local model. It never consulted ProviderStore's active
  remote selection; ProviderStore appeared in HomeActivity
  only in hasAnyModel, an emptiness check.
- HomeActivity's picker callback wrote e.fileName to the
  model_file preference for every pick. A remote entry's
  file name is empty, so picking a remote model in the home
  picker erased the saved local selection and still named
  no remote model anywhere the home resolver read.
- MainActivity's restore path resolves the global selection
  through ModelScope.globalEntry, which consults
  ProviderStore first. That is why the chat header showed
  the truth while the home pill showed a local fallback.

## What changed

- One shared road, no second resolver: ModelScope gains
  homeEntry, which resolves through the existing
  ModelScope.globalEntry (the same call MainActivity's
  restore path and CrewChatActivity already use) and then
  applies the home fallback. HomeActivity.currentModelEntry
  now delegates to ModelScope.homeEntry. The pure seam is
  ModelScope.resolveHome(globalEntry, fallback): the global
  entry when one resolved, else the fallback.
- The recorded fallback stands: when the global selection
  cannot be built synchronously (nothing selected, or a
  remote selection whose model must be fetched), the home
  entry is the first downloaded local model, or null when
  none is on the phone, exactly the old home fallback.
- The home picker callback now writes the stored shape the
  resolver reads, mirroring MainActivity.applyPick: a
  remote pick writes no model_file (the picker sheet has
  already stored the ProviderStore active pair through
  setActivePinned before the callback) and pushes its
  recent by entry id; a local pick clears the active
  provider (the same clear MainActivity's local fallback
  switch makes) and saves model_file, so the local pick is
  the active selection.
- Debugging and telemetry from birth in the new code:
  resolution and picks write plain-words lines through the
  existing diag channel, and counts ride the Beacon pulse
  (https://pulse.itak.live/pulse) as event names only
  (home_model_remote, home_model_local, home_model_none,
  home_pick_remote, home_pick_local), never a model name
  or any content. No new module was created, so no new
  named setting was needed; no value is hard coded beyond
  the event-name constants of the existing pulse surface.

## Seam tests

ModelScope.resolveHome is free of Android state, so the
seam is exercised directly against the compiled classes
(scratch/seam-0.36.122, a JVM harness run over the gate
javac output): a remote global entry resolves to the
remote entry (pill label carries the API word), a local
global entry resolves to the local entry (pill label
carries the Local word), a null global entry resolves to
the recorded first-downloaded fallback, and null with a
null fallback resolves to null. Results are recorded in
the landing note and the PR receipts comment. The Android
wiring around the seam (ProviderStore reads, the
downloaded check) is covered end to end by the emulator
proof below.

## What did not change

- ModelEntry.pillLabel, the picker card
  (ModelPickerSheet), and per-reply ServedStamps: untouched.
- docs/PARITY-LEDGER.md: untouched. This release flips no
  ledger row.

## Gates

Server run (build-0.36.122-tree on the RAID, gate script
scratch/gates-0.36.122.sh, explicit speed-up values from
the lane brief, private CARGO_TARGET_DIR
target-0.36.122, PA_LLAMA_LIB_DIR smoke-libs-0.36.52,
TMPDIR on the RAID, waiter counting only real gate
scripts): wall clock 1,020 seconds including the wait.

- cargo test --workspace: 1,816 passed, 0 failed, 122
  suites, TEST_EXIT=0 (counts re-summed from the log).
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0, empty log.
- Full-tree javac: exit 0, 430 classes, log read directly.
- Seam harness (scratch/seam-0.36.122, run over the gate
  javac classes): PASS remote-active, PASS local-active,
  PASS nothing-selected-fallback, PASS nothing-at-all,
  SEAM_ALL_PASS.

Server release build: APK 142,862,672 bytes (cap
146,800,640), sha256
6a7d8314755a64bac2d34b5dc103d3d24a1bddb82267077e051f85364762df5a,
signer SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45
ec85cb7d unchanged, readelf clean on all 8 native
libraries, strings sweep zero for "AndroidHarness" and
"Sanuu7" across classes.dex and every .so. dumpsys
versionCode 165, versionName 0.36.122, verified before
captures.

## Proof

Emulator harness122 on ubuntu-server, adb port 6484
(cloned from harness115, so it inherited that proof's
downloaded local model and its fixture provider with the
remote model kilo-auto/free, no real key). Captures in
app-captures/captures/122-*:

- 122-home-local.png and 122-chat-local.png: with the
  local model picked in the HOME picker, the home pill
  and the chat pill both read the local entry (on this
  base's label rule: "Qwen3.5-0.8B Q4_K_M · Local").
- 122-home-api-picked.png and 122-chat-api-picked.png:
  with kilo-auto/free picked in the HOME picker, the home
  pill reads "kilo-auto/free · API" and the chat pill
  reads the same. This is the exact step that could not
  be shown before this release. 122-home-api.png and
  122-chat-api.png show the same pair for the remote
  selection the clone inherited at first launch.
- 122-home-local-restored.png: picking the local model
  again in the home picker restores the home pill to the
  local entry.

Label wording note, stated plainly: this base predates
the 0.36.115 landing, so the pill text here is composed
by the base label rule (name, quant, "· Local" or
"· API"). The 0.36.115 clean-name rule is untouched by
this release and lands ahead of it in landing order;
once both are in, the same resolved entries render as
"Qwen3.5-Local" and "kilo-auto/free-API". What this
release proves is the ENTRY each header resolves, which
was the defect.

## PHONE-PROOF remainder

None for the entry resolution: all three drive steps
were proven on the emulator above. The standing phone
check at landing is the combined one: after 0.36.115 and
this release have both landed, on David's phone select
an API model, open Home, and confirm the home pill reads
the remote clean name plus API, matching the chat
header; then pick the local model and confirm the home
pill returns to the local clean name plus Local.
