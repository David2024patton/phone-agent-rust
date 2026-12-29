# Critic Engine for VS Code and Cursor

Minimal editor extension for the Critic rule engine (TODO
T-I.15). It owns no rule logic: on save, and on command, it
runs the `critic-engine` CLI (the Go host of the shared
`critic_engine.wasm`, in `cmd/critic-engine` of the
cortex-critic-workbench repo) and surfaces the engine's
deterministic findings as editor diagnostics, with the rule
id as the diagnostic code.

## Install for local use

No marketplace publish is part of this package. To run it:

1. Build the CLI and make sure it can find the engine wasm:

   ```bash
   cd cortex-critic-workbench
   go build -o ~/bin/critic-engine ./cmd/critic-engine
   ```

2. Open this folder in VS Code or Cursor and press F5 (Run
   Extension), or package it with `vsce package` and install
   the .vsix through the Extensions view's Install from VSIX
   action.

## Commands

* Critic Engine: Scan This File
* Critic Engine: Scan Workspace

## Settings

* `criticEngine.cliPath`: the CLI binary (default
  `critic-engine`, resolved on PATH).
* `criticEngine.wasmPath`: the engine wasm; empty lets the
  CLI resolve it.
* `criticEngine.bundlePath`: a rules bundle downloaded from
  `/api/admin/engine/bundle.json`; empty scans with the
  engine's seed pack.
* `criticEngine.scanOnSave`: scan each file on save (default
  on).

Diagnostics are information, not a gate: the extension never
blocks a save. The blocking surface is the Git pre-commit
hook in `scripts/critic-engine-pre-commit.sh`.
