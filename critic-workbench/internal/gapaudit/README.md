# internal/gapaudit

Carries the pure policy of the
reverse-audit loop (TODO T-H.26 pattern 9): after a
full panel, extra passes get the material plus the
cumulative finding list and hunt only for gaps. The
loop is bounded two ways: it stops after two
consecutive rounds that add nothing new (convergence),
and it never runs past a hard round cap that shrinks
as the material grows. Hitting the cap is reported as
a cap, never as convergence.

## Public surface

Functions and methods: `FilterNew`, `Key`, `RoundCap`.

Constants and variables: `EmptyRoundsToConverge`, `FormatVersion`, `StopConverged`, `StopError`, `StopRoundCap`.

## Neighbors

Imports: `internal/panel`.
