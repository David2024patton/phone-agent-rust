# internal/riskscore

Implements deterministic, intake-time material risk
scoring for TODO T-H.41 ("Risk Lanes for the Critic").

Same material always produces the same score and band, with every
contributing factor recorded so any lane decision is auditable. No
LLM calls and no model self-confidence scores appear here.

## Public surface

Types: `Band`, `Factor`, `Input`, `Result`, `Thresholds`.

Functions and methods: `DefaultThresholds`, `Score`.

Constants and variables: `BandHigh`, `BandLow`, `BandMedium`, `FormatVersion`.

## Neighbors

Imports: `internal/diag`.
