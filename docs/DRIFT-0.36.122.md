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

## Proof

Filled in at proof time in the landing note
(scratch/0.36.122-landing-state.md): emulator harness122
on port 6484, local pill, remote pill on home and chat,
and the switch back to local.

## PHONE-PROOF remainder

Filled in at proof time. Anything the emulator cannot
prove stays listed here with exact steps for David's
phone: select an API model in the picker, return Home,
and read the home pill; it should name the remote model
with the API word, matching the chat header.
