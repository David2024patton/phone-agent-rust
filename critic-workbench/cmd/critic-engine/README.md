# critic-engine CLI

Local runner for the Critic rule engine (TODO T-I.15, spec v3
universal wasm execution). It loads the exact same
`critic_engine.wasm` the server hosts, through the same
`internal/ruleengine` wazero host the server's Bridge wraps,
and evaluates the same TargetSnapshot and rule shapes. A
catch here is the catch the server precheck would make at
zero LLM tokens. There is no second engine implementation:
one wasm artifact, three hosts (server wazero, this CLI,
the browser host in `flutter-app/web/engine_host.js`).

## Build and run

```bash
go build -o critic-engine ./cmd/critic-engine
./critic-engine [flags] [file-or-dir ...]
```

With no paths, material is read from stdin as one file.
Directories are walked in sorted order (`.git` is skipped)
and flattened through the server's own snapshot builder, so
paths in findings are the paths as given on the command line.

The wasm artifact is found through `-wasm`, then
`CRITIC_ENGINE_WASM_PATH`, then `engine/dist/critic_engine.wasm`
relative to the working directory. Build it with
`engine/build-wasm.sh`. Pass `-wasm-sha256` (or set
`CRITIC_ENGINE_WASM_SHA256`) to pin the artifact: a mismatch
refuses to run, fail closed, exactly as on the server.

## Rules: seed pack or a downloaded bundle

With no `-bundle`, the CLI evaluates the module's own seed
pack (the `seed_rules` export the server hydrates its store
from). To evaluate the server's current rule set, including
learned rules, download the bundle from the admin door and
point the CLI at it:

```bash
curl -H "Authorization: Bearer <admin key>" \
  https://critic.alphaflux.net/api/admin/engine/bundle.json \
  -o engine-rules-bundle.json
./critic-engine -bundle engine-rules-bundle.json ./src
```

The bundle's `bundle_sha256` is verified against its rules
array before anything is evaluated; a corrupted bundle is
refused loudly.

## Exit status and -fail-on

* `0`: no finding reaches the `-fail-on` severity.
* `1`: at least one finding reaches it.
* `2`: usage, load, or eval error.

`-fail-on` accepts `critical`, `high`, `medium`, `low`, and
`never`, and defaults to `high`. `-format json` prints the
engine's raw result document byte for byte (the parity
contract across the three hosts); the default text format
prints one block per finding plus a summary line.

## Debugging door

`-request file.json` evaluates one EvalRequest JSON document
verbatim instead of scanning paths. This is how the three
host parity test feeds identical bytes to every host, and
how a refused rule can be reproduced locally from a captured
server request.

## Git pre-commit hook

`scripts/critic-engine-pre-commit.sh` runs this CLI over the
staged files and blocks the commit when a finding reaches
the configured severity. See the header of that script for
installation and its `CRITIC_ENGINE_*` configuration.
