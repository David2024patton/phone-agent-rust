# RUNBOOK

## Build the workspace (phase 0)
    export PATH="$HOME/.cargo/bin:$PATH"
    cargo check --workspace
    cargo clippy --workspace
    cargo fmt --check

## Android build (lands with phase 1)
The Kotlin shim in app-android/ builds the Rust core through
cargo-ndk and bundles the .so files into the APK. arm64-v8a is the
only ABI the first target device needs.

## Updating the hardware fit data
1. Check the number at its source (device page, chip reference, or
   a recorded run).
2. Update the page under docs/hardware/ with the source class.
3. Update core/02-model-store/devices.toml in the same commit.
4. Note the change in CHANGELOG.md.
