# internal/secrets

Stores the workbench's few operator and per-user
secrets (the global MiMo API key and per-user GitHub tokens)
encrypted at rest in the workbench database.

Values are encrypted with AES-256-GCM under a key that comes only
from the CRITIC_SETTINGS_KEY environment variable (base64 or hex,
32 bytes). The key is never stored, never logged, and never
derived from anything else: when the variable is absent the store
reports ErrNoKey and the settings endpoints refuse, because a
fallback key compiled into the binary would be no encryption at
all. Plaintext values are never logged either; diag records only
that a secret was set or cleared, with its scope and key NAME.

Records live in the ccw_setting table, one small record per secret,
written through an explicit DTO (record below) with the same
discipline as cmd/workbench's persister: an explicitly tagged ID
field that always wins, plus a shadow field tagged json:"id" that
soaks up the record id SurrealDB injects on read (see the persist
package comment for the restart bug that discipline prevents).

## Public surface

Types: `RecordShape`, `RecordStore`, `Store`.

Functions and methods: `Clear`, `Configured`, `Get`, `IsSet`, `New`, `NewWithKey`, `Set`.

Constants and variables: `EnvKey`, `ErrNoKey`, `KeyGitHubToken`, `KeyMiMoAPIKey`, `KeyProviderAPIKey`, `ScopeGlobal`, `Table`.

## Neighbors

Imports: `internal/diag`.
