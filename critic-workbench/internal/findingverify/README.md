# internal/findingverify

Is the findings verification stage
(TODO T-H.26 pattern 2, from the Qwen Code study): after
the panel merges, a cheap-model verifier re-checks the
surviving findings in small batches before any verdict
is read from them.

The discipline is downgrade-not-delete. The verifier
answers one verdict per finding: keep, downgrade, or
reject. Code, not the model, enforces what each answer
may do:

- keep leaves the finding untouched.
- downgrade lowers its confidence (the verifier's own
lower value when it names one, else a fixed step),
never below 1. The finding stays in the report,
visibly weaker.
- reject removes the finding, and ONLY for a
top-severity (critical or high) finding whose
rejection quotes material that contradicts it: the
quote must be an actual substring of the material
under the evidence gate's normalization. A reject
that does not meet that bar, on any severity, is
converted to a downgrade and counted as one, so a
verifier can never silently delete a finding it
merely doubts.

Findings the verifier never answers for (a batch that
failed, an index it skipped) are kept untouched: the
stage weakens or removes only on a stated verdict that
passed the discipline, and its Report counts every
outcome so the stage's effect is auditable.

## Public surface

Types: `Action`, `ChatFunc`, `Outcome`, `Report`, `Verdict`.

Functions and methods: `ApplyVerdicts`, `Outcomes`, `ParseVerdicts`, `Shard`, `VerifyAll`, `VerifyBatch`.

Constants and variables: `ActionDowngrade`, `ActionKeep`, `ActionReject`, `DowngradeStep`, `FormatVersion`, `MaxBatch`.

## Neighbors

Imports: `internal/panel`.
