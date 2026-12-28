# DRIFT 0.36.115: model pill label (David FIX)

David's fix (2026-12-27 14:45 EST): the header model pill must
stop showing the quant and size. His example format, verbatim:
"Qwen3.5-Local" or "Qwen3.5-API". The pill shows the clean
model name plus Local or API, nothing else.

## What changed

- ModelEntry.pillLabel() is the one shared pill rule, as it
  was before this release: the chat header
  (MainActivity.refreshHeader) and the home header
  (HomeActivity.surfaceHost.modelShortName, through
  HomeSurface) both render it, and a full source sweep found
  no other place composing a pill label. CrewChatActivity has
  no model pill. The fix changed the single shared rule, not
  per-screen copies.
- New shape: cleanName(display name) + "-" + Local or API.
  The separator and the two run words are named constants on
  ModelEntry (PILL_SEPARATOR, PILL_LOCAL_WORD, PILL_API_WORD).
  Local or API is decided by ModelEntry.isRemote, the same
  fact the pill already used.
- cleanName cuts the ".gguf" ending and then repeatedly cuts
  trailing "-segments" while the last segment has a quant
  shape (the existing isQuantSegment: Q4_K_M, Q8_0, IQ4_XS,
  F16, F32, BF16) or a size shape (new isSizeSegment: a
  number ending in B or M, 0.8B, 2B, 35B, 270M, with an
  optional leading A for a mixture-of-experts active size,
  A3B). The first segment that is neither stops the cut, so
  variant words in a name are never eaten, and a name made
  only of quant and size segments falls back to the raw name
  so the pill never reads as a bare run word.
- Worked examples (unit-checked by hand against the compiled
  class before the gates): Qwen3.5-0.8B-Q4_K_M cleans to
  Qwen3.5 (pill "Qwen3.5-Local"), LFM3-Omni-2B-Q4_K_M to
  LFM3-Omni, Qwen3.5-35B-A3B-Q8_0 to Qwen3.5, Llama-3-8B to
  Llama-3, AlphaSi stays AlphaSi (pill "AlphaSi-API").

## What did not change

- The picker card: ModelPickerSheet is untouched, so the
  model's card still shows the full detail (title, size
  text, quant-bearing file identity in the subtitle facts)
  exactly as before.
- Per-reply model stamps (the 0.36.61 ServedStamp surface)
  are a different surface and are untouched.
- docs/PARITY-LEDGER.md is untouched: this is a David fix,
  not a parity ledger item.

## Known edge

- A name whose size segment is not trailing keeps it: the
  catalog's heresy variant file (Qwen3.5-4B-SOMPOA-heresy-v2
  with a trailing Q4_K_M quant) cleans to
  "Qwen3.5-4B-SOMPOA-heresy-v2", because the cut only takes
  suffixes, per David's wording ("without its quant/size
  suffixes"). The quant, which was the trailing segment,
  is gone.

## Gates

Local full run (the equally valid gate of record), scripts
scratch/gates-0.36.115-local.sh and
scratch/gates-0.36.115-rest.sh, private CARGO_TARGET_DIR,
CARGO_BUILD_JOBS=2, summary ending ALLDONE:

- cargo test --workspace: 1,787 passed, 0 failed, 118
  suites, TEST_EXIT=0.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0.
- Full-tree javac: exit 0, 413 classes, log read directly.

Run history, for honesty: the first launch was killed
mid-compile by a service restart drain and relaunched; the
test phase then completed green, but clippy and the first
javac attempt died on the shared VM disk quota (os error
122, the campaign-wide ceiling, not this tree). This lane
deleted its own rebuildable incremental target dir and the
rest script reran clippy, fmt, and javac green.

Server release build (build-0.36.115-tree on the RAID):
APK 142,629,200 bytes, under the 146,800,640 feed cap,
sha256 634293abbcfd09a241c0a6c7eb8d10c6cf8c918add8682f0a
90e38edc2c45a3f. dumpsys versionCode 158, versionName
0.36.115, verified before captures. Signer SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45
ec85cb7d, unchanged. readelf clean on all 8 native
libraries. Strings sweep: zero hits for "AndroidHarness"
and zero for "Sanuu7" across classes.dex and every .so.

## Proof

Emulator harness115 on ubuntu-server, adb port 6414
(cloned from harness113; the AVD .ini had to be written by
hand because the 113 clone carried none). The server
rebooted mid-proof (about 21:15 EST, uptime reset to 1
minute); the emulator was relaunched from the same RAID
AVD and the proof finished on it. Captures in
app-captures/captures/115-*:

- 115-home-local.png: home header pill reads
  "Qwen3.5-Local" for the on-device Qwen3.5-0.8B
  (Lightweight tier, downloaded in the proof drive). No
  quant, no size.
- 115-chat-local.png: chat header pill reads
  "Qwen3.5-Local" for the same model.
- 115-chat-api.png: chat header pill reads
  "kilo-auto/free-API" for a remote model served by a
  provider added in the proof drive (the Kilo preset, no
  key). Two longer remote ids were also read in the UI
  dump in full ("prime-intellect/intellect-4:free-API",
  "~recursive/flint-latest:free-API"); their screenshots
  truncate at the 320 px emulator width, which is the
  pill's own ellipsizing, not the label rule.
- 115-picker.png and 115-picker-card.png: the picker
  card for the same local model, content untouched by
  this release, still showing its full detail as the app
  renders it: provider (On-device engine), Current, 4K
  ctx, and the size (0.53 GB while not downloaded).
  115-mymodels.png: the My models row for the same model
  reading "533 MB · GGUF · On this phone - Current".
  Note, stated plainly: no surface in this build renders
  a quant string on the picker card; the quant lives in
  the model file identity (model-0.8b-q4_k_m.gguf),
  which is where the old pill read it from. The card
  content was not touched, per the brief.

PHONE-PROOF remainder, one item: the API pill on the
HOME header. It cannot be captured on this base, and the
blocker is not the label rule: HomeActivity resolves the
entry its pill names locally only
(HomeActivity.currentModelEntry reads the model_file
pref against the local catalog list and falls back to
the first downloaded local model; it never consults
ProviderStore's active remote selection, which only
MainActivity's restore path does). Picking a remote
model in the home picker writes an empty fileName to
that pref, so the home pill keeps naming the local
model. The shared pillLabel rule itself is proven for
API on the chat header above, and the home header
renders the same pillLabel. Closing this remainder
needs a home-header entry-resolution change (name the
active remote selection on home, the way the chat
header does), which is outside this fix's stated scope
and is flagged here for the coordinator as a follow-up
release. On David's phone the same remainder applies:
select an API model, open Home, and the home pill is
the step that cannot show it until that follow-up lands.
