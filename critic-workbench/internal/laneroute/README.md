# internal/laneroute

Implements risk-lane routing and the v1 shadow
authority boundary for TODO T-H.41 ("Risk Lanes for the Critic").

Routing decides how hard the workbench judges (light, standard_verify,
strict); authority decides what a verdict is allowed to do. In v1,
every run has Shadow=true and approves nothing.

## Public surface

Types: `Decision`, `Lane`, `Policy`.

Functions and methods: `DefaultPolicy`, `Route`.

Constants and variables: `FormatVersion`, `LaneLight`, `LaneStandardVerify`, `LaneStrict`.

## Neighbors

Imports: `internal/diag`, `internal/riskscore`.
