# TODO

## Phase 0 (scaffold) - done when
- [x] Cargo workspace with all 17 core modules and 2 shared modules
- [x] Hardware and model fit reference under docs/
- [x] Device rules as data in core/02-model-store/devices.toml
- [ ] Workspace compiles clean (cargo check, clippy, fmt)
- [ ] Repo published and verified on GitHub

## Phase 1 (first shippable milestone, from PLAN.md)
- [ ] 01-config: named settings with defaults for the TCL
- [ ] 02-model-store: catalog, fit estimator reading devices.toml
- [ ] 03-downloader: Hugging Face search and resumable GGUF download
- [ ] 04-inference: llama.cpp session on the real TCL, streaming chat
- [ ] app-android: minimal shell that hosts the core and shows chat
- [ ] Proof on the real phone: download Qwen3.5-4B Q4_K_M in the app
      and hold a conversation on device

## Later phases
See PLAN.md phases 2 to 7: voice in and out, perception, actions,
approvals, skills, memory, pals, cloud brain, local API.
