# TODO

## Phase 0 (scaffold) - done when
- [x] Cargo workspace with all 17 core modules and 2 shared modules
- [x] Hardware and model fit reference under docs/
- [x] Device rules as data in core/02-model-store/devices.toml
- [x] Workspace compiles clean (cargo check, clippy, fmt)
- [x] Repo published and verified on GitHub

## Phase 1 (first shippable milestone, from PLAN.md)
- [ ] 01-config: named settings with defaults for the TCL
- [ ] 02-model-store: catalog, fit estimator reading devices.toml
- [ ] 03-downloader: Hugging Face search and resumable GGUF download
- [ ] 04-inference: llama.cpp session on the real TCL, streaming chat
- [ ] app-android: minimal shell that hosts the core and shows chat
- [ ] Proof on the real phone: download Qwen3.5-4B Q4_K_M in the app
      and hold a conversation on device

## Phase 1 quick build (2026-12-15, ahead of the module plan)
David asked for a tryable APK the same day. app-android ships a
Java shell plus a JNI bridge straight to llama.cpp (pinned commit
4530d1c): in-app download of the SOMPOA Q4_K_M file, streaming
chat, and diagnostics (step log, native crash last-words marker,
Share debug log button). The Rust core modules above remain the
plan; the bridge is the seam they plug into.
- [x] APK built, signed (app-android/SIGNING.md), delivered to
      David in chat 2026-12-15
- [x] Host smoke proof: the bridge's exact call sequence ran on
      this machine against the real 2.71 GB model file. Template
      applied, 26 prompt tokens, reply generated, SMOKE OK
- [ ] On-device proof: David installs and converses on the TCL

## Later phases
See PLAN.md phases 2 to 7: voice in and out, perception, actions,
approvals, skills, memory, pals, cloud brain, local API.
