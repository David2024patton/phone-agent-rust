# Critic Rule Engine (Rust core)

The deterministic rule engine from `docs/RULE-ENGINE-SPEC.md`
(TODO Phase I). One Rust core evaluates declarative JSON
rules against a TargetSnapshot; the Go workbench hosts the
compiled `.wasm` in wazero interpreter mode with zero host
capabilities, and promotes the findings onto a run at zero
LLM tokens.

## Layout

- `src/types.rs`: the wire contract (schema_version "1.0"):
  EvalRequest, Snapshot, Rule, EngineResult.
- `src/lib.rs`: the evaluator, the compile-time sorted
  primitive dispatch, and the two ABI shells of spec 2.5:
  the wasm shell (alloc, dealloc, eval_rules, seed_rules)
  on wasm32 builds, and the native C ABI
  (critic_eval_rules, critic_free_output) on native
  builds, declared for C hosts in
  `include/critic_engine.h`.
- `src/primitives/`: one module per primitive: the six
  from spec section 3 (`pattern`, `html_dom`, `http_header`,
  `sequence_order`, `supply_chain`, `ci_workflow`) plus
  `ast_taint`, the engine v2 tree-sitter taint primitive
  (T-I.14) covering Go, JavaScript, TypeScript, Python
  and Rust. SQL is named but not built: a rule naming it
  is refused by name (see the ast_taint module doc).
- `src/cshim.rs` and `csys/`: the freestanding libc shim
  that lets the tree-sitter C grammars link into the
  zero import wasm module (allocation in Rust, stdio and
  misc stubs in C, headers in `csys/include`).
- `src/seeds/pack_a.rs`: the Pack A seed rules (spec 5.1)
  as declarative JSON.
- `src/bin/engine-cli.rs`: native stdin/stdout harness the
  Go differential parity test drives.
- `tests/pack_a_fixtures.rs`: a positive and a negative
  regression fixture per Pack A rule.

## Build and test

```sh
cargo test
./build-wasm.sh   # writes dist/critic_engine.wasm and prints its SHA-256
./build-dist.sh   # writes both snap-on artifacts plus dist/SHA256SUMS
```

The wasm build needs `clang` on PATH (the tree-sitter
grammars are C, compiled by the cc crate); build-wasm.sh
checks for it and names the fix when it is missing.

## Snap-on artifacts (T-I.20)

`build-dist.sh` packages the standalone release artifacts
into `dist/`: `critic_engine.wasm` for wazero and browser
hosts, and `libcritic_engine.so` / `libcritic_engine.a`
carrying the native C ABI for C, Python, and Mojo hosts.
Both evaluate the exact same EvalRequest JSON against the
same ccw_engine_rule JSON packs; `tests/c_abi_fixtures.rs`
pins the C-ABI output byte identical to the core the wasm
export wraps. `dist/SHA256SUMS` records every artifact's
digest, and a host pins the digest before loading, the
same fail closed habit as the server's wasm pin. The Go
host for inference daemons is `internal/torchd`.
