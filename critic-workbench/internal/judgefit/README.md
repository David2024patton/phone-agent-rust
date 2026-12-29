# internal/judgefit

Is the judge shelf (Lane A, pack-fed program, 2026-12-09):
it measures a judge before any pack is cut for it, using
the canonical repomix audit-pack toolkit's judge_fit.py,
and keeps the result on a shelf the later pack lanes read.

A fit runs judge_fit.py for a judge spec (a local server
on David's cards, or an API model) through an exec seam,
parses the manifest the script writes with --json-out, and
stores it as one current manifest per judge identity (kind,
server host, model). A refresh replaces the current
manifest and keeps the replaced one as the prior. The
stored record keeps the numbers separate and verbatim:
the model's trained maximum context, the served context,
the effective context, and the slice budget, plus the
provenance label the script stamps (MEASURED, LOOKED_UP,
or ESTIMATED), the name of the constraint that binds, the
GPU pool's total and free VRAM where reported, and the
raw manifest JSON whole.

A drift check re-runs the script with --check-manifest
against the stored manifest: exit 0 is clean, exit 3 is
drift with the script's DRIFT lines stored on the record
with the check's stamp. Lane D calls it before dispatch.

The toolkit scripts are canonical and live outside this
repo; config names their directory
(CRITIC_AUDIT_PACK_SCRIPTS_DIR). When the directory or the
script is absent, or no shelf storage is attached, the
shelf reports itself unconfigured through its doors and
nothing else in the app changes: no boot failure, no
effect on any existing path.

Debug and telemetry ride the house seams from birth: diag
events for fit started, completed, and failed, and for
drift clean, detected, and failed, each carrying the judge
identity and (on completion) the binding constraint; and
one judge_fit_runs_total outcome per script run through
the observe seam the app wires to internal/metrics.

## Public surface

Types: `FitRecord`, `FitView`, `Host`, `Result`, `Runner`, `Service`, `Settings`, `Shelf`, `ShelfStore`, `Spec`.

Functions and methods: `Attach`, `Configured`, `DriftCheck`, `ExecRunner`, `Fit`, `Get`, `HandleCreateFit`, `HandleDriftCheck`, `HandleGetFit`, `HandleListFits`, `Identity`, `List`, `Load`, `New`, `NewShelf`, `NewShelfStore`, `Save`, `ScriptPath`, `ScriptsConfigured`, `SetRunner`, `SetStore`, `Store`, `Validate`, `View`.

Constants and variables: `DefaultTimeout`, `DriftClean`, `DriftDetected`, `DriftUnchecked`, `ErrBadSpec`, `ErrNotFound`, `ErrStoreUnconfigured`, `ErrUnconfigured`, `KindAPI`, `KindLocal`, `ScriptName`, `TableJudgeFit`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/persist`, `internal/surrealdb`, `internal/webapi`.
