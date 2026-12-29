# traindata

The training dataset export (Wave 2 Lane H, 2026-12-09):
sweeps critic-log records and writes the rows they mark
train_ready into a JSONL dataset file, one row per line,
each row in the critic log's train triple shape.

## What marks a row ready

The record's own marks, in the critic log format
(docs/critic-log), never this module's invention:

- `train_ready` is true, AND
- `fix_status` is "fixed" (the fix landed), AND
- `recheck` is "zero" (the recheck came back clean), AND
- the record's `train` field is a well-formed triple:
  exactly three messages, roles system, user, assistant in
  order, every content non-empty.

The marks must agree: a record claiming train_ready while
its fix_status or recheck disagrees counts as not ready.
A record claiming ready whose triple is missing or
misshapen counts as malformed. Not-ready and malformed
records are counted and skipped, never fatal, never
written. Blank lines are skipped uncounted.

The running workbench holds no fix or recheck state for
the findings it produces: store.Finding carries no such
fields, and no product code reads or writes a critic log.
So the sweep reads the marks from critic-log JSONL files
an operator places in the source directory, and a sweep
over an empty source exports zero rows honestly rather
than inventing a fix lifecycle. The interlock: Lane K
(incremental checking) is the future feeder. Its per-repo
delta rechecks are what will write critic-log records
carrying the ready marks for this workbench's own
findings; until then, run closes sweep whatever records
the operator has placed, and a run's own findings export
zero rows.

Rows carry the finding's provenance fields when the
source record carries them: ts, repo, panel, critic,
severity, category, target, fix_commit, and the Lane D
pack fields (pack_bundle_id, pack_slices,
pack_source_commit, judge_fit_id, calibration_verdict,
calibration_factor, counting_label).

## Where datasets land

One file per sweep, written by temp file plus rename into
the dataset directory (config TrainDatasetDir, env
CRITIC_TRAIN_DATASET_DIR, default
/var/lib/critic-workbench/training-datasets), named
training-dataset-<UTC timestamp>.jsonl. The source
directory is config TrainSourceDir (env
CRITIC_TRAIN_SOURCE_DIR, default
/var/lib/critic-workbench/critic-logs); every *.jsonl
file in it is read in name order. A missing source
directory is an empty sweep, not an error.

## The switch and the doors

The house switch pattern, the packroute shape: the export
ships ON. The stored switch is one record in the global
scope of ccw_setting under the key `train_export`;
config's TrainExportEnabled (CRITIC_TRAIN_EXPORT_ENABLED)
is the deployment opt-out beneath it. Either layer off is
the named opt-out: run closes sweep nothing and the
export door refuses by name, naming the layer.

- Run close: internal/runexec calls NotifyRunClosed when
  a panel run lands done. It no-ops when the module was
  never attached or the posture is off; the sweep runs in
  a goroutine and can never fail or delay the landing.
- GET /api/admin/train-export: the posture view (enabled,
  off layer, both layers' states, storage state, and the
  two directories).
- PUT /api/admin/train-export: move the stored switch.
  Error code train_export_unconfigured (503) when no
  record store is attached.
- POST /api/admin/train-export/export: sweep now; answers
  the dataset path and the counts (source files, written,
  skipped not ready, skipped malformed). Error code
  train_export_off (409) when the posture is off.

Checked reads (Posture, CurrentChecked) refuse on a
corrupt stored record (ErrCorruptSetting) or a store read
failure; display reads (Current) fall back to the default
posture.

## Seams

- Switch over secrets.RecordStore (nil store =
  unconfigured: reads serve the config layer over the
  default, writes refuse). Attach builds the production
  switch over the workbench database at boot; SetStore is
  the test seam.
- Observer: sweep outcome counts feed the metrics
  exporter's train_dataset_rows_total counter through
  SetObserver, installed by the cmd/workbench wiring.
