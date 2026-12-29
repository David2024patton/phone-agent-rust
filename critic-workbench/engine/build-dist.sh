#!/bin/sh
# Build the standalone snap-on SDK release artifacts into
# dist/ (TODO T-I.20): critic_engine.wasm for wazero and
# browser hosts, and libcritic_engine.so / libcritic_engine.a
# carrying the native C ABI (critic_eval_rules +
# critic_free_output, spec 2.5) for C, Python, and Mojo
# hosts. Both artifacts are the same Rust core evaluating
# the same ccw_engine_rule JSON, so a host can switch
# between them without changing rule packs.
#
# dist/SHA256SUMS records the digest of every artifact;
# those digests are what a host pins before it loads an
# artifact, the same fail closed habit as the server's
# CRITIC_ENGINE_WASM_SHA256 pin.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

# The wasm half (also refreshes dist/critic_engine.wasm).
./build-wasm.sh >/dev/null

# The native half: cdylib + staticlib from the same tree.
cargo build --release
mkdir -p dist
cp target/release/libcritic_engine.so dist/libcritic_engine.so
cp target/release/libcritic_engine.a dist/libcritic_engine.a
chmod a+r dist/libcritic_engine.so dist/libcritic_engine.a

cd dist
sha256sum critic_engine.wasm libcritic_engine.so libcritic_engine.a > SHA256SUMS
cat SHA256SUMS
