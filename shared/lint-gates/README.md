# lint-gates

The gate setup every module runs: cargo fmt check, clippy with the
workspace lint table, and each module's own tests. A module that does
not pass its gates is not done. Phase 0: the workspace lint table
lives in the root Cargo.toml; per-module gate scripts land with the
first behavior code.
