# internal/judgeroute

Owns the server-wide judge route switch
(2026-11-14, David's order after the hand-done MiMo switch:
"There should be a switch that we can just switch everything
real fast"). The switch is one stored setting with three
positions, and it defines the SERVER route: any run whose
account resolves to provider "server" judges through the
position the switch is on. Accounts with their own explicit
provider profile never consult it.

local       the local judge (config LocalBaseURL/LocalModel)
mimo_paygo  MiMo pay-as-you-go (MIMO_API_KEY_PAYGO)
mimo_plan   MiMo Token Plan (MIMO_API_KEY_PLAN)

The setting lives in the ccw_setting table under the global
scope, in the same RecordShape every settings record uses,
so flipping it is one record write: no restart, no env file
edit, no container recreate. This package holds no secret
values in any output shape: resolution returns the key only
to the dispatch path that builds the client, and the state
view carries key-set booleans, never values.

## Public surface

Types: `Inputs`, `KeySource`, `Resolved`, `Route`, `Service`, `State`.

Functions and methods: `All`, `Configured`, `Current`, `CurrentChecked`, `New`, `Parse`, `RecordID`, `Resolve`, `Set`, `States`, `Valid`.

Constants and variables: `Default`, `ErrCorruptSetting`, `KeySourceLegacy`, `KeySourceNone`, `KeySourceNotNeeded`, `KeySourceOwn`, `Local`, `MiMoPayGo`, `MiMoPlan`, `SettingKey`.

## Neighbors

Imports: `internal/diag`, `internal/secrets`.
