# internal/config

Owns every operational limit and endpoint for the
Cortex Critic Workbench. Limits are configuration with defaults,
never magic constants compiled into other modules. No secret value
is ever logged: MiMoAPIKey and CortexAPIToken appear in String
output only as set or unset.

## Public surface

Types: `Config`.

Functions and methods: `AFDBCacheTTL`, `AFDBConfigured`, `Defaults`, `GHAppConfigured`, `IdempotencyWindow`, `Load`, `LocalJudgePrefillFloor`, `PanelCallTimeout`, `PanelTimeout`, `PanelUnitTimeout`, `ProviderDialTimeout`, `PublicProfile`, `RequestTimeout`, `ResultsGHAppConfigured`, `RetryBackoffBase`, `RetryBackoffCap`, `RetryProbeTimeout`, `RetryProbeWaitMax`, `RiskCohortAuthorList`, `RiskCohortRepoList`, `RiskNeverLightList`, `SessionTTL`, `String`, `TelemetryInterval`, `Validate`, `WalkTimeout`.

Constants and variables: `EnvPrefix`, `FormatVersion`, `GateRunIDStampPath`, `PublicDomain`.
