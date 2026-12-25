# DRIFT 0.36.25: NG10 R5, the custom reasoning editor and the CEL merge

## What this release is

NG10's last piece. R1 (0.36.17) shipped the ladder and
left the picker's "Add a custom mapping" line pointing at
an editor that did not exist; R4 (0.36.18) shipped the
bounded CEL evaluator (core/28-reasoning-cel) with no
production caller. R5 builds the editor, the global
config store the configs live in, and the request-time
merge that runs a chosen custom mapping through the
evaluator at the one resolve seam. The
`thinking_mapping_*` settings R4 deferred land here too.

## What was built

Core (core/16-cloud-brain):

- `custom_reasoning.rs`: the config type
  (`levels` plus `mapping`), the routed-identity key
  (SHA-256 hex of provider id, provider type name, base
  URL with trailing slashes trimmed, and model id,
  joined with NUL characters; the API key is never part
  of the key), the original's name normalization (trim,
  lowercase, collapse whitespace, underscore, and hyphen
  runs to one space; "off"/"none"/"disabled" become
  "disabled"; the x-high spellings become "xhigh"), the
  exact validation strings, the seed vocabulary
  (reported levels, else native labels with a TOGGLE
  spec's non-OFF shown as "On", else ["On"]), the port
  of `CustomReasoning.resolve` (exact wire match of the
  stored choice; the requested-level branches gated on
  no saved config; the entry default and first/last
  non-disabled branches; the native match of the base
  resolution; the last level), save validation (the
  port of `ReasoningMapping.validate`: normalize, the
  local refusal, the no-inherited refusal, then CEL
  validation against EVERY level), the request-time
  mapping patch, and the merge over a built body.
- `reasoning_store.rs`: the global store, one JSON file
  (`files_dir/reasoning_configs.json`) mapping key to
  config, with get, put, and delete by key and nothing
  else. Configs live only here; a chat's selection
  carries only the chosen level NAME per key.
- `reasoning_defaults.rs`: the inherited CEL
  expressions (the port of `ReasoningDefaults.inherited`
  and its budget form), generating per family the same
  fields the native patch builds. A drift-guard test
  evaluates the inherited expression at every offered
  level's custom-vocabulary mirror name for six family
  fixtures (compat effort, compat toggle, router
  effort, router toggle, router budget, Responses
  effort, Anthropic adaptive, Anthropic budget) and
  asserts equality with the native patch, so the two
  forms cannot drift apart silently.
- `ResolvedThinking` carries the custom config, the
  chosen level, and the effective request mapping; its
  label, active, and detail implement the original's
  custom getters, including the four detail suffixes
  ("Native on/off control", "Reasoning mapping
  required", "Inherited model/provider mapping",
  "Custom CEL request mapping").
- 01-config gains the six settings R4 deferred:
  `thinking_custom_levels_max` (16),
  `thinking_custom_level_name_max_chars` (32),
  `thinking_mapping_max_chars` (8,192),
  `thinking_mapping_result_max_chars` (32,768),
  `thinking_mapping_max_depth` (32),
  `thinking_mapping_error_max_chars` (500).

The evaluator boundary, the load-bearing design fact:
CEL runs ONLY when a custom config is in play. Native
picks never touch the evaluator. When custom is in
play, the native fields are built first from the
custom-resolved thinking (spec style forced to
AUTOMATIC, effort and budget nulled, the toggle field
preserved on the copied spec), then the effective
expression (the user's mapping when non-blank, else
the inherited per-family expression) is evaluated at
the chosen level and merged OVER the body: nested
objects merge recursively, everything else replaces,
an explicit JSON null DELETES the field. Evaluation or
validation errors fail the send with the plain
"Reasoning mapping: ..." text, never a silent fallback.

Seam and shell:

- `nativeProviderThinkingJson` gains `providerId` and
  `customLevelsJson` (the plan's fifth parameter) and
  returns, beside the R1 fields, the config key, the
  custom flag and vocabulary, the chosen wire name, the
  evaluated `mappingPatch`, and `error`. Both body
  builders gain `mappingPatchJson`, applied after the
  native patch merge. Six editor natives (config key,
  editor open data, per-level preview, save validation,
  store put, store delete) and the editor caps in the
  provider config JSON.
- The chosen-name layers merge in ThinkingSupport
  (global map, then the thread's `thinkingCustomLevels`,
  then the Pal snapshot's `thinkingCustom` map) and ride
  beside `thinkingLevel` through ChatEngine,
  RemoteProvider (all three send sites settle a mapping
  refusal in the site's own idiom), Router, ChatRunner,
  and AgentRunner.
- The picker menu lists the CUSTOM levels only when a
  config is in play (the chosen one checked), else the
  native levels; "Customize thinking" and "Add thinking
  level" always follow, so a model with no native levels
  still reaches the editor. The new
  `CustomReasoningSheet` is the editor on the picker's
  sheet shape: seeded levels with rename (length filter
  at the name cap), move up and down, remove, and add
  (disabled at the levels cap); a collapsible Advanced
  request mapping section with the inherited expression
  as the field's hint and the field capped at the
  mapping setting; a live per-level request-fields
  preview (300 ms debounce); auto-detect from a fresh
  catalog read; Save through the core's full validation
  with refusals in the plain popup shape; Use defaults
  deletes the config.

## Proof (own emulator instance, harness25)

Dedicated AVD clone harness25 on ubuntu-server (port
5566, wiped data), APK built on the server from this
branch's tree; dumpsys verified versionCode 69 /
0.36.25 before any capture. Fixture doors:
scratch/ng10-fixture/fixture_r5.py on ports 18225 and
18226 (two providers, one model id), request bodies
logged verbatim. Captures in
scratch/proof-0.36.25/.

- r25-505: the native menu (Low, Medium, High from the
  door's reported vocabulary) with "Customize thinking"
  and "Add thinking level" following.
- r25-506: the editor seeded from the reported
  vocabulary, carrying the original's help text word
  for word.
- r25-507: the advanced section: the inherited
  expression as the field hint, and its evaluation as
  the per-level preview (Disabled shows
  `{"reasoning_effort": "none"}`).
- r25-511: levels shaped to [Disabled, Low, High] and
  the mapping `reasoningLevel == "disabled" ?
  {"reasoning": {"exclude": true}} :
  {"reasoning_effort": reasoningLevel, "max_tokens":
  null}` typed in; the preview evaluates it per level
  (Disabled the exclude object; Low and High the effort
  word with max_tokens null). Save landed; the picker
  row then read "Thinking: High / Custom CEL request
  mapping".
- r25-512: the menu now lists the custom levels only.
  Picking Disabled, the wire body at the fixture
  carried `"reasoning":{"exclude":true}` and no
  reasoning_effort. Picking High, the wire body
  carried `"reasoning_effort":"high"` and NO
  `max_tokens` key at all: the mapping's explicit null
  deleted the natively built field, matching the
  preview field for field.
- r25-515 and r25-516: a malformed mapping (`{`) shows
  "Reasoning mapping: Unexpected end of expression."
  in the preview, and Save refuses with the same text
  in the plain popup. A case-only duplicate level name
  refuses with "Reasoning levels must be unique
  (ignoring case)." in the same shape.
- Use defaults deleted the config; the row returned to
  the native detail line.
- r25-517 and the follow-on: keying. The same model id
  on the second door (different base URL) opened a
  fresh editor with no saved config; after a config
  was saved on the second door (its row then reading
  "Inherited model/provider mapping"), the first
  door's editor still showed no config. Two doors, two
  independent configs, as the keying requires.
- r25-518: auto-detect re-read the door's list and
  re-adopted the reported vocabulary as the levels.

One bug the proof drives found and this release fixes:
the picker's editor entry took its entry from the
sheet's current-entry fields only, which are empty for
a remote current on the threadless home form, so
"Customize thinking" silently did nothing there. The
menu's entry search now mirrors the thinking row's own
search (current entry, by-file entry, then the active
remote entry in the fetched lists), and the drive
above ran through that fix.

## Deliberate differences and notes

- The plan's section 1.10 differences stand as written
  for R5: the ladder and the editor live in the model
  picker on the current model's card, at David's
  direction, not in the chat header; observable behavior
  (levels offered, detail strings, editor contents) is
  the original's.
- The original's exact validation string "Each level
  needs a name of 1–32 characters." contains an en dash
  (U+2013) in its range. It is kept verbatim for
  fidelity; it is the one non-ASCII character this
  release ships in a user-facing string, and it comes
  from the original, not from our prose.
- Compat BUDGET with no toggle field: the original's
  inherited expression for that family is its effort
  expression, while our native compat patch for the
  same spec is empty (the direct compat road degrades
  BUDGET to AUTOMATIC by design, R1's settled shape).
  The inherited form is the original's verbatim shape
  and is kept; the drift guard therefore covers BUDGET
  on the router road, where both forms exist.
- The inherited-expression builder has no Gemini arm:
  this tree has no Gemini wire (R3 lands it in 0.36.23,
  ahead of this release in the wave). A Gemini-typed
  model in this tree resolves through the compat forms
  its spec takes; when R3 and R5 are both in, the
  Gemini ladder's custom path rides the same seam with
  no R5 change needed, because keying and resolution
  are wire-family driven, not family coded.
- Provider type names in the key follow the original's
  vocabulary (OPENAI_COMPAT, ANTHROPIC,
  OPENAI_RESPONSES), mapped from our wire kinds.
- The editor's level rows use text buttons (Up, Down,
  Remove) rather than drawn glyphs; the sheet shape and
  behavior are the picker's, the controls are words.

## Honest gaps

- The local-model editor drive (plan Drive 8) was not
  run: this emulator instance carries no downloaded
  local model, and the local editor path (levels only,
  the local refusal on a mapping) is covered by unit
  tests instead of a capture.
- Drive 7's cap edges (a 17th level, a 33-character
  name, an 8,193-character mapping) are pinned by unit
  tests at the core (the exact refusal strings,
  interpolated from the settings) and by the editor's
  input filters and disabled Add button; they were not
  each driven on the emulator.
- The request-time refusal (a stored mapping that
  stops evaluating) is unit-tested at the seam; the
  editor's save validation makes it unreachable through
  the UI in this build, so no capture drives it.
- Auto-detect's confirmation toast faded before its
  capture; the re-adopted levels are the capture's
  evidence.

## Gates

- cargo test --workspace: 1,358 passed, 0 failed
  (98 suites), on the branch tree.
- clippy on pa-android-core, pa-cloud-brain, pa-config,
  pa-reasoning-cel: exit 0, no findings in this
  release's files (one field-reassign warning found and
  fixed during the run).
- cargo fmt: clean. Full-tree javac: clean (350 class
  files, standing warnings only).
- Release APK from the server build: 134,580,274 bytes
  (cap 146,800,640), versionCode 69, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged, readelf sweep clean (six libraries; every
  NEEDED is a sibling or libm/libdl/libc).

## Merge-turn addendum (the finisher, on the rebase over 0.36.24)

The rebase over R3 and R3b surfaced the one seam this DRIFT
already named: with the Gemini wire now in the tree, the two
R5 matches over ProviderKind were non-exhaustive. The merge
turn closed them in R5's own shapes, not by widening R3's:
`type_name` gained the Gemini arm ("GEMINI", the original's
ProviderType vocabulary, Llm.kt line 29), `thinking_kind`
gained the Gemini arm, and `inherited_expression` gained a
Gemini arm (budget specs index the shared budget lookup,
effort specs speak the level word, both carry
includeThoughts as the negation of the disabled test),
guarded by two new drift-guard fixtures (gemini-2.5-pro and
gemini-2.5-flash for budget, gemini-3-flash for effort)
asserting the evaluated expression equals `gemini_patch`
at every offered level. The RemoteProvider send site was
combined by hand: the wire token road from R3 with the
mapping refusal and the mapping patch riding both body
builders, as at the other two send sites. Combined gates:
cargo test --workspace 1,382 passed, 0 failed; clippy exit
0 (standing warn-only lints only); fmt clean; full-tree
javac exit 0.
