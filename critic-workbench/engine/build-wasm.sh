#!/bin/sh
# Build the engine's wasm32 artifact and print its SHA-256.
# The digest is what the server's CRITIC_ENGINE_WASM_SHA256
# pin must equal; the host refuses to run the engine on a
# mismatch (spec 6.3, fail closed).
#
# Since T-I.14 the engine links tree-sitter grammars, which
# are C. The wasm build therefore needs clang (the cc crate
# looks for it by name) plus the freestanding libc shim
# headers in csys/include: the target stays
# wasm32-unknown-unknown with zero host imports (spec
# section 4), so no WASI sysroot is used; the small libc
# surface the C code needs is declared in csys/include and
# implemented in Rust in src/cshim.rs.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v clang >/dev/null 2>&1; then
    echo "build-wasm.sh: clang is required to compile the tree-sitter grammars for wasm32 (apt-get install clang)" >&2
    exit 1
fi
export CFLAGS_wasm32_unknown_unknown="-I$PWD/csys/include"
cargo build --release --target wasm32-unknown-unknown
mkdir -p dist
cp target/wasm32-unknown-unknown/release/critic_engine.wasm dist/critic_engine.wasm
chmod a+r dist/critic_engine.wasm
sha256sum dist/critic_engine.wasm
