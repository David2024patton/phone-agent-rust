# DRIFT 0.36.102: U7, the built-in provider card is
backed by its real serving provider

Version 0.36.102, versionCode 145 placeholder (final code
assigned at landing). Branch release/0.36.102 off
phase1-chat-apk at f7ef1b3 (0.36.53).

## The question the U7 row asked

Whether ours' built-in provider card (ProviderCatalog,
15 of 15 models, Active) is backed by a real serving
provider or is display data only. The sweep that raised
it said settling it meant tracing the card's tap target
in ProvidersActivity.java. Traced in this cycle, against
the original source in source/androidharness.

## The original

llm/HarnessProvider.kt is a real LlmProvider object:
create() returns a provider whose streamChat serves
pooled models keyless to the Kilo or Pollinations door
and custom models over the probed Zen wires, with the
free limit normalization on the Kilo road.
data/ProviderRepository.kt always carries
HarnessProvider.config in its providers flow, so the
original's built-in card is that serving config itself,
not a picture of one.

## Ours before this release: split in two

The serving half was real, but only behind a saved
record:

- Core preset id harness, display name Alpha83 since
  the 0.36.58 name scrub (plumbing id and stored keys
  unchanged), Zen base, default model kilo-auto/free,
  the one free shelf preset.
- core/16-cloud-brain harness_pool: pool, route,
  sanitize, Zen gate, wire probe plan.
- HarnessStore in the shell and RemoteProvider
  generateHarness / generateHarnessPooled: pooled
  models post keyless to their pool door, custom models
  go through the Zen gate, probe, and pinned wire.
- Since 0.36.61 (parked branch at this base, respected
  here and not rebuilt), every reply from that road
  carries a ServedStamp captured at production time
  naming the model that actually produced it.

The card half was display data only:

- ProviderCatalog carried HARNESS_MODELS_ENABLED 15,
  HARNESS_MODELS_TOTAL 15, and HARNESS_ACTIVE true as
  Java constants. The real fallback pool is 2 models
  and a refreshed pool varies, so 15 was never a count
  of anything serving.
- The card name area had a content description but no
  tap target. Its overflow opened a Phase 1 slot page
  and Manage models opened a Not built yet slot page.
- Its Enabled toggle wrote ProviderSettings
  harness_enabled, a flag no serving path read:
  RemoteProvider never consulted it.
- Nothing created a serving record for the card. A
  fresh install's ProviderStore list is empty; the
  serving road was reachable only after the user saved
  a harness preset record through the Add provider
  sheet on a separate path.

Verdict on the row as found: PLACEHOLDER was correct
for the card, even though a serving provider existed
elsewhere in the app. This release joins them.

## What shipped

- New core module core/16-cloud-brain/src/harness_card.rs:
  card_status computes the card from HarnessConfig and
  the real pool. Total is the pool size, enabled is the
  pool size only while both the config switch and the
  card toggle are on, serving requires enabled plus a
  non-empty pool, and active requires serving plus the
  active selection. The name comes from the preset
  catalog, so it reads Alpha83. Six unit tests pin the
  fallback count at 2 (not 15), a refreshed pool at its
  real size, both off switches, and the empty pool.
  Debugging and telemetry from birth: the JNI seam logs
  a diag line when an empty pool makes the card report
  not serving, and the shell pulses harness_card_selected
  and harness_card_record_created (Beacon,
  https://pulse.itak.live/pulse, event names only).
- JNI seam: nativeHarnessCardJson(poolJson, cardEnabled,
  isActive) in app-core provider_jni, declared in
  Core.java, returning the card JSON including the exact
  statusLine.
- HarnessStore.ensureServingRecord: finds the harness
  preset record, or creates and saves it from the preset
  values (catalog name, Zen base and default model from
  the named settings, enabled from the card toggle).
  selectServing sanitizes the model against the live
  pool and pins the selection with setActivePinned.
  cardJson hands the shell the core decision.
- ProvidersActivity: opening the screen ensures the
  serving record. The card status line renders the core
  decision, with a pool size fallback if the core gives
  no answer. Tapping the name area selects the serving
  record. The overflow and Manage models open the
  serving record's real edit form. The Enabled toggle
  syncs the record enabled flag and clears the active
  selection when the active serving provider is turned
  off. Your providers skips the harness record, because
  the card is its row.
- ProviderCatalog: the 15/15/Active constants are gone.
  harnessStatus now formats live counts handed to it.
- RemoteProvider: the Harness road refuses with code
  provider_disabled and a plain message while the card
  toggle or the record enabled flag is off, with a diag
  line and the provider_request_error pulse, so the
  toggle the card shows is the toggle that serves.

## Honest gaps and deliberate differences

- Manage models opens the serving record's edit form,
  which is where its models are listed and tested. A
  dedicated per-model on and off list for the pool is
  still not built; that was not what U7 asked, and no
  card element claims it now.
- The card ensures its record on the Providers screen
  only. A fresh install that never opens Providers still
  has no harness record until one is saved or Providers
  is opened; chat paths are unchanged in that state.
- The refreshed pool count on the card follows the
  stored Kilo catalog through the existing pool JSON,
  so it changes only when a refresh has run, exactly
  like the serving pool itself.
- ServedStamp (0.36.61) is not in this base; nothing
  here touches the stamp path, and the harness serving
  road it stamps is the same road this card now fronts.

## Proof

PHONE-PROOF (emulator not run for this lane; the exact
end test for David or the landing lane):

1. Install the proof APK, open Providers. The built-in
   card reads Built-in, 2/2 models on a fresh install
   (the fallback pool), not 15/15, and a harness preset
   record now exists in the provider store.
2. Tap the card name area. The card gains the Active
   word, and a new chat runs on the Alpha83 provider
   with the default model kilo-auto/free.
3. Send a chat. The reply is served by the pooled road
   (Kilo door for kilo-auto/free) and, once 0.36.61 has
   landed, its stamp names that model.
4. Switch the card Enabled toggle off. The status line
   drops to 0/2, the Active word is gone, and sending a
   chat on that provider fails with the plain switched
   off message instead of serving.
5. Switch it back on, tap Manage models, and confirm
   the serving record's edit form opens (name Alpha83,
   Zen host), not a slot page.

## Gates

Filled in the landing note and the PR receipts after
the gate run: cargo test --workspace, cargo clippy
--workspace --all-targets, cargo fmt --check, and the
full-tree javac with its log read directly.
