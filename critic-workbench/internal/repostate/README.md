# repostate

Per-repo state for incremental checking (Wave 2 Lane K,
2026-12-09) and the living project brief that rides in the
same record (Lane L).

## What it owns

- The state record (table `ccw_repo_state`, one current
  record per repo, keyed by the canonical repo identity
  owner/repo): the baseline commit and file inventory
  captured at the first full run, the watermark commit
  (the last closed run's head), the living brief with its
  version (the prior brief kept on the record), and run
  linkage.
- The pending captures (table `ccw_repo_pending`, one per
  run): the prepare-time facts a run's close consumes, so
  the close path never re-derives them.
- The brief itself: seeded at the first run from the
  checkout's docs/RULES.md, docs/MAP.md, the relational
  map summary (docs/relational-map/INVENTORY.md), and
  STATUS or STATUS.md when present, each source named
  found or stated missing, never invented. Every close
  appends a dated entry (run id, range checked, verdict,
  surviving finding counts by severity, decisions the run
  record carries). Past the config budget
  (RepoBriefBudgetBytes), the oldest middle entries fold
  into a one-line summary naming the folded count and the
  run and date range; nothing is silently dropped.
- The incremental switch: one record in the global scope
  of ccw_setting under the key `incremental_checking`, in
  the shared secrets.RecordShape, over config's
  IncrementalCheckingEnabled as the deployment layer.
  Default ON when never saved.
- The admin doors: GET /api/admin/repo-state?repo= (the
  state headline), GET /api/admin/repo-state/brief?repo=
  (the brief alone), GET and PUT
  /api/admin/incremental-checking (the posture). Error
  codes: repo_state_unconfigured (503),
  repo_state_not_found (404), repo_state_bad_request
  (400), incremental_checking_unconfigured (503).

## The watermark discipline

- Capture (prepare time) records facts and seeds the
  brief. It never moves the watermark.
- OnRunClosed (the runexec landing, beside Lane H's
  dataset trigger) is the only place the watermark
  advances: to the closed run's head, only when the run
  settled done. A failed or refused run never reaches it.
- A first or fallback capture re-bases the baseline and
  inventory at close; a diffing capture advances only the
  watermark.
- A pending capture is superseded by the repo's next
  capture, so a run that never closes cannot advance the
  watermark later.

## Neighbors

- internal/packdispatch calls Lookup and Capture through
  its RepoState seam and stamps the decision on its
  Result; this module imports packdispatch for the seam
  types, never the reverse.
- internal/runexec wires the service into the pipeline,
  prepends the brief to the panel sections, and calls
  OnRunClosed at landing.
- internal/packroute is the switch pattern this module's
  switch follows, shape for shape.
