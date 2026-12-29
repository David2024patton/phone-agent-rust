# internal/torchd

Is the drop-in rule engine adapter for a
torch-style inference daemon (spec 2.4, TODO T-I.20): the
same critic_engine.wasm the workbench hosts, loaded
through the same hash pinned wazero bridge, screening
text on its way into and out of generation.

ScreenPrompt is the pre-prefill firewall: it runs before
a prompt reaches the model and blocks indirect prompt
injections, exposed keys, and anything else the rule set
names. ScreenOutput is the post-generation verifier: it
runs before generated text is released, and a block is
the trigger point where the host daemon runs its one
shot self-correction (regenerate once with the findings
fed back) before it would rather withhold the output.
The adapter never touches the generation path itself;
policy lives in the rules, not in the token loop.

The rules come from a bundle file in the exact shape the
workbench's GET /api/admin/engine/bundle.json door serves
(spec 2.5), so every rule the Critic learns protects the
daemon as soon as a fresh bundle lands on disk. The
adapter watches the file: every screen first checks
whether the file changed and hot-reloads it when it did,
with no restart and no dropped calls. Watch adds a
background poll for daemons that would rather reload
before the next call than on it.

Fail closed throughout: a bundle that does not verify
never loads, an engine error blocks the text it was
screening, and a bad bundle edit keeps the last good rule
set in force while the failure is reported through diag
and LastReloadError, never silently swallowed.

## Public surface

Types: `Adapter`, `Config`, `Verdict`.

Functions and methods: `BundleSHA256`, `Close`, `LastReloadError`, `New`, `Reload`, `RuleCount`, `ScreenOutput`, `ScreenPrompt`, `Watch`.

## Neighbors

Imports: `internal/diag`, `internal/ruleengine`.
