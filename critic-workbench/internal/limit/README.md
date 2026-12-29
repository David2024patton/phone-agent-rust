# internal/limit

Is the workbench's attempt budget module
(modularity lane, Lane 8, Critic 8): the per-IP fixed
window attempt counter the sign-in, setup, code, and MCP
doors share, plus the environment override reader its
constructors use. The HTTP middleware that answers 429
stays with the wiring in cmd/workbench.

## Public surface

Types: `Limiter`.

Functions and methods: `Allow`, `EnvIntOr`, `LoginClientIP`, `LoginLimiterFromEnv`, `MCPLimiterFromEnv`, `NewBudgetLimiter`, `NewLoginLimiter`, `SetupLimiterFromEnv`.

Constants and variables: `DefaultLoginMaxAttempts`, `DefaultLoginWindowSec`.
