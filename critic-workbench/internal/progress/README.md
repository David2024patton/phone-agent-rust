# internal/progress

Is the in-memory progress hub for panel runs.

The web layer streams these events over SSE. A browser that drops
and reconnects asks the hub for the run history and replays it, so
no progress is lost to a refresh. Percentages are calculated here
in one place: a run percent is the mean of its five critics, and
the global percent is the mean of the run percents.

## Public surface

Types: `Event`, `Hub`.

Functions and methods: `CriticPercent`, `GlobalPercent`, `History`, `NewHub`, `Publish`, `RunIDs`, `RunPercent`, `Subscribe`.

Constants and variables: `PanelSize`.
