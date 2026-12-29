# internal/calib

Is the calibration gate (Lane C, pack-fed program,
2026-12-09): it proves that the token counting the audit
pack pipeline relies on agrees with the judge that will
read the packs, records the verdict per judge, and gives
Lane D a run-start gate that refuses dispatch under
unproven counting.

A calibration runs the canonical toolkit's
verify_pack.py --calibrate for a judge against a pack
bundle's first pack. The script submits a 50,000 character
sample from the pack to the judge's server and compares
the server's prompt token count with the local count.
Within 2 percent the verdict is CALIBRATED and the judge's
counting is upgraded to MEASURED. Outside it the verdict
is MISCALIBRATED and the script prints a correction factor
to multiply local counts by. When no server answers the
verdict is SKIPPED, with its reason, and it changes
nothing.

The judge's server coordinates (base URL, model, kind)
come from its shelved fit record in internal/judgefit: a
judge that was never fitted cannot be calibrated. The
bundle comes from internal/packbuild through its
BundleStore seam; the sampled pack is the bundle's first
slice when it carries slices, else its first mode pack,
read through the seam and staged to a temp file for the
script, so any bundle store backend works.

## Record keying: one verdict per judge

Records key on the judge identity alone, one current
record per judge, with the replaced verdict kept on the
new record as the prior, the judge shelf's pattern. The
bundle is provenance, not part of the key, and the record
carries it as such (bundle id, pack file, source stamp,
and the counting label the bundle's verify record held at
calibration time).

The keying follows the skill's semantics: calibration
compares the judge server's tokenizer against local
counting. That is a fact about the judge and the local
counter, not about any one bundle; the bundle only
supplies sample text. The toolkit's own step 11 says the
upgrade lands "for that judge", and its re-check
instruction after a MISCALIBRATED verdict is to re-check
the remaining slices with the factor, which only makes
sense if the factor belongs to the judge across bundles.
Keying per bundle would force a fresh calibration for
every pack build of the same repo against the same judge
and would let two bundles disagree about one judge's
tokenizer. The gate still binds each dispatch to its own
bundle separately: it reads the bundle's verify record
fresh on every decision, so a stale calibration can never
launder an unverified pack.

## The gate

`Gate.Decide` is the run-start gate Lane D calls before
dispatch, given the judge identity and the bundle about
to go out. It refuses, in order: a bundle whose verify
record is not PASS on both the slice and mode pack
verdicts (ErrUnverifiedPack); a judge with no calibration
record (ErrNotCalibrated); and a judge whose latest
calibration was SKIPPED (ErrCalibrationSkipped, carrying
the stored reason verbatim, because SKIPPED changes
nothing and there is no proven counting to dispatch
under). A CALIBRATED judge returns the MEASURED label
with factor 1. A MISCALIBRATED judge returns the bundle's
own counting label with the stored correction factor for
the caller to apply to local counts before dispatch.

Parsing is strict on purpose. The verdict comes from the
script's CALIBRATION line alone; the counts the contract
prints are required for CALIBRATED and MISCALIBRATED; the
correction factor must match a strict numeric pattern and
parse positive. Any breach, a non-zero exit, or a script
that cannot start is a failed calibration
(ErrCalibrateFailed): nothing is stored, the prior verdict
stands, and the factor never degrades to a silent 1.0.

The toolkit scripts are canonical and live outside this
repo; config names their directory
(CRITIC_AUDIT_PACK_SCRIPTS_DIR, shared with Lanes A and B)
and the run bound (CRITIC_AUDIT_PACK_CALIB_TIMEOUT_SEC,
default 180). When the directory or the script is absent,
or either store is unattached, the doors answer 503 with
the calib_unconfigured code and nothing else in the app
changes: no boot failure, no effect on any existing path.
A failed run answers 502 with calib_failed.

Debug and telemetry ride the house seams from birth: diag
events for calibration started, recorded, and failed, each
carrying the judge identity; and one
pack_calibration_runs_total outcome per calibration run
through the observe seam the app wires to
internal/metrics.

## Public surface

Types: `CalibRecord`, `CalibStore`, `CalibView`, `Decision`, `Gate`, `Host`, `PreviousView`, `Result`, `Runner`, `Service`, `Settings`.

Functions and methods: `Attach`, `Calibrate`, `Configured`, `Decide`, `ExecRunner`, `Get`, `HandleCreateCalibration`, `HandleGetCalibration`, `HandleListCalibrations`, `List`, `Load`, `New`, `NewCalibStore`, `NewGate`, `Save`, `ScriptPath`, `ScriptsConfigured`, `SetRunner`, `SetStore`, `Store`.

Constants and variables: `CountingMeasured`, `DefaultTimeout`, `ErrCalibrateFailed`, `ErrCalibrationSkipped`, `ErrNoPack`, `ErrNotCalibrated`, `ErrNotFound`, `ErrStoreUnconfigured`, `ErrUnconfigured`, `ErrUnverifiedPack`, `ScriptName`, `TableCalibration`, `VerdictCalibrated`, `VerdictMiscalibrated`, `VerdictSkipped`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/judgefit`, `internal/packbuild`, `internal/persist`, `internal/surrealdb`, `internal/webapi`.
