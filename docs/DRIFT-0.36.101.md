# DRIFT 0.36.101: U5 per-model local limits UI

## What shipped

- The per-model limits record, one for one with the
  original's `LocalModelLimits` (LocalModelCatalog.kt):
  context, input, output, threads, backend, promptThreads
  (nullable), thinkingMode, speculative. The original's
  defaults (2048, 1536, 512, 4, AUTO, null, AUTO, OFF),
  its `validate()` rules with its exact messages, its
  thinking `enabled(requested)` rule, and its stored enum
  names all carry over. The record lives in
  core/01-config/src/local_limits.rs with unit tests,
  including the original's own `{}` parse case.
- Named settings in core/01-config beside the record: the
  preset sizes (2048, 4096, 8192), the default context
  (2048), the model max context (8192), the default
  threads ceiling (4), the runtime overhead in the memory
  estimate (640 MiB, the original's estimatedMemory room),
  the KV bytes per token (0, see gaps), and the
  experimental flag (off, the original's default). Saved
  records sit in the settings file in the
  `local_model_limits` map, keyed by catalog entry id,
  merged one model at a time like the learned context
  limits map beside them.
- The settings sheet (LocalModelSettingsSheet.java),
  opened from a downloaded model's card menu on the Local
  models surface: the model title, the next-reply note,
  the memory presets with the 3 to 1 split and the custom
  note, the RAM estimate with its fit verdict, the
  warnings, the speed boost switch, the thinking choice
  with its help lines, Fine-tune with the five number
  fields and the speed boost method choice, Reset
  defaults, Cancel, and Save. A refused save shows the
  core's reason in a plain popup and opens Fine-tune, as
  the original does. The processor choice renders only
  when the experimental setting is on, as in the original.
- The wiring: app-core local_limits.rs builds the one
  JSON object the sheet renders (effective record,
  presets, active preset, estimate, fit, warnings,
  defaults for Reset), local_limits_jni.rs carries the
  read, the validated save into settings.json, and the
  last refusal text. LocalProvider reads the saved record
  at load: the load uses the record's context and threads
  in place of the two hard constants (CTX_TOKENS 4096 and
  LOAD_THREADS 4, now only the no-record fallback), and
  every generate caps its tokens at the record's output.
- Diagnostics and telemetry from birth: every refusal
  (unknown model, parse, validation, write) lands in the
  diagnostic log with its reason, the provider logs the
  record it loaded, and the sheet pulses
  local_limits_sheet_open and local_limits_saved (event
  names only, no content) to the Beacon collector.

## Honest gaps

- Backend and speculative are stored, validated, and
  shown on the sheet, but the local engine does not
  consume them yet: our llama session exposes no GPU
  offload or n-gram speculative switch, so a GPU or
  NGRAM record saves and reloads faithfully and the run
  still executes on the CPU path we have. The original
  gates the processor choice behind its experimental
  flag for the same reason; ours does the same. The
  thinkingMode record likewise saves and reloads; the
  per-turn thinking instruction still resolves through
  the NG10 ladder seam, and the record's enabled() rule
  is carried and tested in the core for the day the two
  meet.
- The input field is stored and validated, and the
  warnings judge it against the context, but no generate
  path truncates the prompt to it yet: our bridge takes
  one prompt per turn and has no input cap parameter.
  The original passes input to its native generate calls.
- The memory estimate counts the model file, its
  companion, and the 640 MiB runtime room, with the KV
  term present but zero: our catalog carries no per-model
  KV bytes per token fact (the original's specs carry
  one), so the named setting ships 0 rather than invent a
  number. The estimate is therefore a floor, and the fit
  verdict uses the existing fit_tight fraction of total
  RAM rather than the original's device profile rules
  (ours has no LocalDeviceProfile port).
- Our catalog carries no per-model trained length, so
  the one named local_limits_model_max_context (8192,
  the original spec's own default) caps presets and
  judges the trained-length warning for every model.
- The original persists each record as its own JSON file
  beside the model and asks resource consent on save;
  ours persists in the one settings file (the dashboard
  ready home every other record here uses) and saves
  without a consent step, because our warnings are
  estimates that inform, as the original's own comment
  says, and never gate.
- The original sheet is a Compose bottom sheet with its
  glass styling; ours is a plain dialog in this app's own
  shell style, with the same sections, order, and words
  where the words are the feature.

## Proof

- PHONE-PROOF (emulator state recorded at park): the
  end-test steps are: install the proof APK, download or
  seed one local model, open Settings, Local models, open
  the model's card menu, tap Model settings, pick the
  Medium preset and save, reopen the sheet and confirm
  4096/3072/1024 persisted, set Reply length to 0 under
  Fine-tune and save and confirm the popup reads "Input
  and output must be positive numbers." with Fine-tune
  open, reset defaults and confirm 2048/1536/512, then
  start a chat on that model and confirm the diagnostic
  log carries the local provider limits line with the
  saved values.
