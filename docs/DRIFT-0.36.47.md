# DRIFT 0.36.47: NG31, user-created custom settings sections

## What was ordered

Parity ledger NG31: the original lets users add custom
settings sections, editable by the agent; ours had a
fixed hard-coded section list. The study note (settings
by asking, with agent-built custom settings sections)
confirms this is an agent surface as well as storage.
This release builds the storage and the user surface,
and exposes the sections through the same keyed access
the built ins use, so NG32's agent settings tools can
edit them in the next release. Built in sections are
unchanged.

## What was built

### The module (core/01-config, custom_sections.rs)

Its own module, one job: user sections holding keyed
string values.

- `CustomSection` (id, name, icon, ordered entries) and
  `CustomEntry` (key, value), serialized inside the
  settings file as the `custom_sections` field, so the
  sections persist in the settings store beside every
  built in setting and survive restart.
- Caps are named settings, never literals in the logic:
  `custom_sections_max_sections` 24, 
  `custom_sections_max_name_chars` 40,
  `custom_sections_max_keys_per_section` 60,
  `custom_sections_max_key_chars` 64,
  `custom_sections_max_value_chars` 2000. The first
  three match the original's MAX_SECTIONS, MAX_NAME,
  and MAX_ITEMS.
- Operations: create (unique slug id, unknown icon
  falls back to TUNE from the original's icon list),
  rename and reicon, delete, move, keyed get, set, and
  remove, plus a whole list validation used by the bulk
  apply wire so a bad list changes nothing. Every
  refusal returns a plain reason string.
- Five unit tests cover create, get, set, remove,
  caps, duplicate rejection, icon fallback, and move.

### The keyed access (app-core, custom_sections_jni.rs)

Thin JNI wires over the module, the same shape as the
other settings wires:

- `nativeCustomSectionsJson`: caps, icons, sections.
- `nativeCustomSectionsApplyJson`: validated bulk
  replace; a bad list changes nothing.
- `nativeCustomSectionCreate` and
  `nativeCustomSectionDelete`.
- `nativeCustomSettingGet`, `nativeCustomSettingSet`,
  and `nativeCustomSettingRemove`: the keyed access
  (section id plus key). This is the seam NG32's
  app_settings_find and app_settings_change tools will
  call; no agent tool ships in this release.

Every edit persists the full settings file and diag
logs a plain note naming the event, never a value.

### The shell surface

- Settings: the New section button now asks for a name,
  creates a real section, and opens it. A Your sections
  group renders the user's sections beside the built in
  sections, with entry counts, rebuilt on resume.
- New `CustomSectionActivity`: the section name, its
  keyed values as rows, add entry, edit a value (the key
  is fixed once created), delete an entry, and delete
  the section behind a confirmation.
- Telemetry: the shell sends Beacon pulses carrying the
  event names only (custom_section_created,
  custom_section_value_set, custom_section_deleted),
  never a section name, key, or value.

## Deliberate divergences and honest gaps

- Ours stores keyed values the user types. The
  original's custom sections instead hold live controls
  for built in catalog settings, page links, headings,
  and nested sub-sections (depth 3). Sub-sections,
  headings, page links, an icon picker (icons are stored
  and validated, the create flow uses TUNE), and
  reordering in the UI are not built. The Rust move
  operation exists; no UI calls it yet.
- No agent tool edits sections yet: that is NG32, and
  this release deliberately stops at exposing the keyed
  access it will use. The before and after card with
  Undo from the study note belongs to NG32's change tool.
- Local cargo test did not finish in the lane window
  under parallel campaign load; the server run on the
  byte-identical tree passed in full (below). The local
  pa-config run finished: 66 passed, 0 failed, including
  the five new custom section tests.
- The first server release build failed on a full root
  disk (other campaign lanes); the build tree was moved
  to the RAID offload area and the build rerun clean.
  No code change came from that failure.

## Gates

- Server tree (build-0.36.47-tree, byte-identical):
  cargo test --workspace exit 0, 1,491 passed, 0 failed,
  98 suites; cargo clippy --workspace --all-targets
  exit 0; cargo fmt --check exit 0. Logs read directly.
- Local full-tree javac (aapt2 compile and link, then
  javac over every app source plus the generated
  R.java, UTF-8 encoding): exit 0, 368 classes, the
  standing 8 warnings only. Log at
  scratch/javac-0.36.47.log, read directly.
- Server release build: APK 140,159,235 bytes (cap
  146,800,640), sha256
  90329874098e33ce5be5e510a3d9724de932e1912dc7914c8bd58d3843f43f42.
  Signer certificate SHA-256 begins 175b1863, the
  standing key. aapt2 badging versionCode 91,
  versionName 0.36.47. The APK carries all 8 native
  libraries; the readelf sweep shows every NEEDED entry
  is a system library (libm, libdl, libc) or another
  library shipped in the APK.

## Proof

Emulator harness47 (own AVD clone on ubuntu-server,
adb port 5680, Android 14 / API 34, 1080x2400),
server-built APK installed; dumpsys verified
versionCode 91 and versionName 0.36.47 before the drive.

- Settings opened from the home drawer; the New section
  button's dialog created the Field Notes section and
  opened it (capture 47-ng31-section-created.png).
- The Settings list shows the Your sections group with
  Field Notes beside the built in sections
  (47-ng31-settings-your-sections.png).
- Add entry saved gate_code = 4821
  (47-ng31-entry-added.png); editing the row changed it
  to gate_code = 9034 (47-ng31-entry-edited.png).
- After a force-stop and relaunch, Field Notes still
  held gate_code = 9034 (47-ng31-after-restart.png):
  the section persisted in the settings store.
- Delete this section, confirmed, removed the section;
  the Settings list no longer shows Field Notes or the
  Your sections group (47-ng31-after-delete.png).
