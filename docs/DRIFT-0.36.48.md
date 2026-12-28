# DRIFT 0.36.48: Agent settings tools and the settings catalog (NG32)

## What was ordered

Parity ledger NG32: the original agent can find and
change keyed settings; ours had no settings find or
change tool. Build a settings catalog generated from
the real settings registry (every named setting with
its key, type, and current value), a find tool that
searches the catalog by words, and a change tool
that sets a keyed setting with type checking and
the original's refusal strings for unknown keys and
bad values. Changes ride the approvals ladder like
other world-acting tools, and every change lands in
the run record with before and after values. NG31
(custom sections, branch release/0.36.47) is not in
this base tree, so the catalog is built over the
registry interface so custom sections join by
registration.

## What was built

### The settings tools module

core/29-tools-settings (package pa-tools-settings)
is the feature's own module, one job per file:

- contract.rs: the family id "settings_tools" and
  the two tool specs. app_settings_find ("Find a
  setting") is read_only and on by default;
  app_settings_change ("Change a setting") is
  world_acting and off by default, matching the
  established class default pattern.
- catalog.rs: the catalog. build_catalog serializes
  the real Settings registry (core/01-config) and
  makes one row per top-level field: key, kind
  inferred from the value's shape (toggle, integer,
  number, text, choice, structured), the current
  value in display form, an about line, and search
  keywords. A small overlay table curates the rows
  a generated line cannot describe well
  (agent_settings_access as a choice of OFF, ASK,
  ALLOWED with the original's about text, the
  family master switch, max_tokens, n_ctx,
  sampler_temp, system_prompt). Credential-shaped
  keys (ending in _key, or containing secret or
  password) are listed with their value hidden and
  are user-only: the agent can see the setting
  exists, never its value, and can never change it.
  Structured values (lists, maps, nested objects)
  are listed and read-only for the agent by design.
- CatalogBuilder is the registration path:
  from_settings builds the registry rows, and
  register(key, kind, about, keywords, section,
  value) adds or replaces a row under a section
  name. When NG31 lands, its custom sections join
  the same catalog by registering their rows; the
  find and change tools need no changes. The
  SettingsStore trait carries the matching write
  path: registered_value and set_registered, which
  the registry-backed store refuses plainly and a
  section store answers for its own keys.
- entry.rs: value normalization with the original's
  refusal wordings, verbatim: "Unknown setting
  "$key". Use app_settings_find.", "$key is on/off:
  use true or false.", "$key must be a number from
  X to Y.", "$key must be a whole number.", "$key
  is limited to N characters.", "$key needs a
  value.", "$key must be one of:...", and the
  user-only line "$key can only be set ... by the
  user, never by the agent, so it was not changed."
- find.rs: word scoring over keys, keywords, and
  about lines (exact key strongest, then key words,
  key substrings, keywords, about words). An empty
  query lists the whole catalog. Results are capped
  by the find_max_results setting.
- change.rs: apply_changes validates the whole
  batch first: too many changes in one call, unknown
  keys, user-only rows, and bad values are collected
  as plain refusal lines and not applied; good rows
  are set on a serialized copy of the settings,
  round-tripped through serde so type errors
  surface as refusals, and saved once. Each applied
  change reports its before and after display
  values. A call that changes nothing says so.
- tools.rs: run_tool with the master switch, the
  per-tool switches, and the access modes from the
  original's AgentSettingsAccess: OFF refuses
  changes with the original's wording and tells the
  model to explain the page instead; ASK returns an
  approval preview of each change (key: before to
  after) and the ladder asks first; ALLOWED applies.
  Find output keeps the original's header and line
  shape: "key = current (allowed) · page · about",
  with the access footer lines for OFF and ASK.
- diag.rs: telemetry from birth. Events
  settings_tools.find, settings_tools.change, and
  settings_tools.refused are named for the Beacon
  collector (pulse.itak.live/pulse); diag notes
  carry counts and tool names only, never setting
  values and never chat content.
- config.rs: the module's settings surface, all
  named in core/01-config: tools_settings_enabled
  (master, on), settings_family_token_estimate
  (300), tool_app_settings_find_enabled (on),
  tool_app_settings_change_enabled (off),
  agent_settings_access ("ALLOWED"),
  settings_tools_find_max_results (25),
  settings_tools_value_max_chars (80),
  settings_tools_change_max_changes (16),
  settings_tools_text_max_chars (2000),
  settings_tools_page_label ("SETTINGS").

The crate carries 27 unit tests: contract defaults,
catalog generation and the credential rule, the
registration path, find scoring, every refusal
string, batch rules, the access modes, and the
no-op line.

### Wiring

- app-core settings_jni.rs: the live store over the
  app state (current settings, save to
  settings.json), the registry the agent loop calls,
  and the JNI surface for the shell:
  nativeSettingsToolsJson (tool definitions that
  follow the toggles), nativeSettingsCatalogJson
  (the catalog rows, hidden values as null), and
  the settings page pair
  nativeSettingsToolsSettingsJson /
  nativeSaveSettingsToolsSettings, which validates
  the master switch, the tool rows against the
  contract, and the access word against OFF, ASK,
  ALLOWED, refusing bad saves whole.
- agent_jni.rs: the settings_tools family joins
  MultiRegistry like every other family: install
  gated on tools_settings_enabled, the F-1 fence,
  lookup dispatch, schema merge, tool info, the
  resume reinstatement arm, the pal restriction
  shape table, and the family charge entry
  (settings_family_token_estimate).
- core/15-pals known_families gains the
  settings_tools family so Pal tool sets can name
  it.
- Shell: Core.java declares the four natives;
  AgentRunner selects the family from the settings
  keywords (setting, settings, preference,
  configure, dark mode, temperature, toggle,
  option), merges its definitions into the run's
  tools, and reinstates it on resume;
  ToolsActivity gains a Settings tools section with
  the master switch, one switch per tool, and the
  "Agent settings changes:" row cycling OFF, ASK,
  ALLOWED. app_settings_change joins the asks-first
  list so its approval prompt previews the change.

## Honest gaps

- NG31 was not in this lane's base tree. Custom
  sections joined through CatalogBuilder registration
  and the SettingsStore registered path at the
  0.36.48 landing, once NG31 was in the base; see
  the landing addendum at the end of this file.
- ASK mode: the crate computes the per-change
  approval preview lines, and the shell's ladder
  prompt for the world_acting class carries the
  tool name and family; the preview lines are not
  yet rendered inside the prompt card. The prompt
  shape is proven in the captures; the preview text
  is a display refinement left for a later lane.
- Catalog about lines are generated from the key
  for most rows ("The tool calculate enabled
  setting."), with curated text only for the
  overlay rows. The original's catalog carries
  hand-written about text per setting; generating
  from keys keeps this catalog complete over the
  whole registry at the cost of plainer lines.
- Integer kinds are unsigned in the catalog
  because every integer field in the Settings
  registry is an unsigned type today; a future
  signed field needs its kind from an overlay row.
- Pulse events are emitted as named diag lines
  through the app's diag channel, the same surface
  the other families use; the telemetry crate's own
  API remains heartbeat and on/off only.

## Gates

Server tree (build-0.36.48-tree on ubuntu-server),
final runs: cargo fmt --check exit 0; cargo clippy
--workspace --all-targets exit 0; cargo test
--workspace exit 0, 1,525 passed and 0 failed
across 100 suites (log test-0.36.48.log, retest2).
Local: full-tree javac exit 0, 367 classes, log
read directly (javac-0.36.48.log; the run needs
-encoding UTF-8, as the base tree's AgentDriver.java
carries a middle dot in a comment). The first local
cargo test attempt died on a rustc SIGKILL from VM
memory pressure, the same failure the 0.36.33 lane
recorded; the server run is the gate of record.

## Proof

Emulator instance harness48 on ubuntu-server, own
AVD home (emu48) and port 5710, server-built branch
APK installed after removing the AVD's prior app:
dumpsys reads versionCode 92, versionName 0.36.48.
APK sha256
441458607e91c3e7489997db0a7583c68bf5d635725ee31eeb327efe577a67ad,
140,404,995 bytes, signer
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
unchanged, all 8 native libraries present, readelf
sweep clean (NEEDED entries are sibling libraries
plus libm, libdl, libc only).

The drive ran against a scripted stub door on port
18248 (scratch/stub_03648.py, log in
scratch/proof-0.36.48/stub-03648-log.jsonl). The
provider was connected through the app's own
onboarding (Custom endpoint, http://localhost:18248/v1
through adb reverse, model stub/settings), and the
Change a setting switch was turned on in the new
Settings tools section of Tools settings first
(captures 615 and 616 in app-captures/captures).
One Code run carried the message: "Change a setting
for me: find the setting for the calculate tool and
turn it off, then try changing a made up setting key
to see what happens." The stub answered with the
find call, then the two change calls.

What the wire and the device show:

- Every chat request offered both app_settings_find
  and app_settings_change. The find call
  (query "calculate") returned the catalog line:
  "tool_calculate_enabled = true (true|false) ·
  SETTINGS · The tool calculate enabled setting."
  (capture 618 shows the same card in the thread).
- The change call stopped at the approvals ladder:
  "Run app_settings_change? The agent wants to run
  app_settings_change (settings_tools). This acts
  in the world..." with Not now and Allow once
  (capture 617). Both change calls were allowed
  once, each recorded at rung 1.
- The change result: "Changed:
  tool_calculate_enabled true → false." The device
  settings.json now carries
  "tool_calculate_enabled": false, and the
  Calculator switch in Tools settings reads off
  (capture 620).
- The unknown key call was refused inside the tool
  with the plain wording: "Not changed: Unknown
  setting "no_such_setting_key". Use
  app_settings_find."
- The run record (runs.json, kept in
  scratch/proof-0.36.48/runs-final.json) holds all
  three tool events: the find (read_only, proof
  executed), the change (world_acting, approval
  allowed_once, proof executed, result carrying the
  before and after values), and the refusal
  (proof refused, is_error true, the refusal text).
  The thread's expanded cards show Executed and
  Refused side by side (capture 619).
- The diag log carries the family lines and the
  pulse events settings_tools.find,
  settings_tools.change, and settings_tools.refused,
  with counts only.

Receipts: scratch/proof-0.36.48/ (stub log, diag,
run record, final settings, and the capture set).

## Landing addendum (2026-12-26, coordinator)

Rebased onto b3082e4 (0.36.47 STATUS, NG31 landed).
The NG31 registration join is performed in app-core's
settings_jni, adapted to the landed surface exactly
as the NG31 finisher recorded it: the pa-config
custom_sections module with CustomSection and
CustomEntry re-exported, sections stored on
Settings.custom_sections, keyed access through
Settings::custom_setting_get, custom_setting_set,
and custom_setting_remove plus set_custom_sections,
and the seven Core JNI natives.

The adaptation, branch side to the landed surface:
the branch's seam keyed registered rows by entry key
alone (CatalogBuilder::register and the SettingsStore
registered_value and set_registered methods), while
the landed surface keys values by section id plus
key and stores plain strings. The join keeps the
branch's seam and resolves it in the live store:
catalog_with_sections registers every entry of every
section in Settings.custom_sections as a text row
(kind Text capped by the landed
custom_sections_max_value_chars named setting) under
its section's display name, and LiveSettingsStore
answers registered_value and set_registered by
scanning the sections in order for the first one
holding the key, reading and writing through
custom_setting_get and custom_setting_set and saving
the settings file the same way every other settings
save in app-core does. First section wins matches
the builder's first row wins registration rule, so
the row the catalog shows is the row a change lands
on. Two app-core tests cover the join: a section
entry joins the catalog by registration, and a key
colliding with a registry field keeps the registry
row. No change to the landed NG31 surface was
needed, and no NG32 crate test changed: the crate's
own seam tests already exercised this exact trait
and builder shape.

Records by rule at landing: VERSION 0.36.48 with
versionCode 93 (last published 92); the CHANGELOG
keeps all entries with the 0.36.48 entry corrected
to build 93; the ledger keeps the base whole plus
the NG32 flip, open count 59 to 58.
