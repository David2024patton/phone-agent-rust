# internal/metrics

Is the workbench's OpenTelemetry metrics
export (Lane 6 item 2, Critic 9, 2026-12-07). Until this
lane the tree had no telemetry export at all: the diag
counters and the panel's per-call timings existed only
inside the process, readable on /debug by an admin who
happened to look.

The exporter ships three series to an OTLP/HTTP collector:

- diag_events_total, the diag module's counters (info,
warn, error, refusals, verdicts), split by a kind
attribute, read live from the diag logger's Snapshot at
every collection.
- panel_critic_call_duration, a histogram of judge call
durations in milliseconds with route, model, and
outcome attributes, fed by ObserveCall from the panel
call path (Lane 6 item 3 wires the call sites).
- judge_fit_runs_total, a counter of judge fit script
runs (fits and drift checks) with judge and outcome
attributes, fed by ObserveFit from the judge shelf
(Lane A, pack-fed program, 2026-12-09).

David's telemetry rule binds the shape: the export is OFF
by default behind a settings switch (config's
TelemetryEnabled), and the endpoint comes from config
(OTEL_EXPORTER_OTLP_ENDPOINT) naming our own collector on
our own servers, never a vendor cloud endpoint. Nothing in
this package dials anything until Start is called with the
switch on.

## Public surface

Types: `Exporter`, `Options`.

Functions and methods: `Enabled`, `Flush`, `ObserveCall`, `ObserveFit`, `Shutdown`, `Start`.

## Neighbors

Imports: `internal/diag`.
