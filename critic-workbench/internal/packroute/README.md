# packroute

The pack pipeline switch (Lane D, pack-fed program,
2026-12-09): the settings surface that makes the pack
pipeline the default run path for repo targets, with a named
opt-out.

## What it owns

- The stored switch: one record in the global scope of
  ccw_setting under the key `pack_pipeline`, in the shared
  secrets.RecordShape. Default ON when never saved.
- The posture resolution across both layers: config's
  PackPipelineEnabled (CRITIC_PACK_PIPELINE_ENABLED, the
  deployment opt-out) beneath the stored switch. Either
  layer off routes repo runs to the legacy material path,
  and Posture names the layer holding it off.
- The admin doors: GET /api/admin/pack-pipeline (the
  posture view) and PUT /api/admin/pack-pipeline (move the
  stored switch). Error code pack_pipeline_unconfigured
  (503) when no record store is attached.

## Rules

- The switch ships ON. It exists to be turned off by name,
  not on. An opted-out run is labeled on its run record with
  the layer named; it is never a silent skip.
- Checked reads (Posture, CurrentChecked) refuse on a
  corrupt stored record (ErrCorruptSetting) or a store read
  failure. The run path is a checked caller: it settles with
  the refusal named rather than dispatching, or quietly
  routing to legacy, on a guessed posture. Display reads
  (Current) fall back to the default posture.
- URL and file (text) targets are not repo-shaped and
  always take the legacy path; this switch governs repo
  targets only.

## Seams

- Switch over secrets.RecordStore (nil store = unconfigured:
  reads serve the config layer over the default, writes
  refuse). Attach builds the production switch over the
  workbench database at boot; SetStore is the test seam.
- The pipeline (internal/packdispatch) consumes Posture
  through its own narrow Switcher interface; the run path
  (internal/runexec) wires this package's Store() into it.
