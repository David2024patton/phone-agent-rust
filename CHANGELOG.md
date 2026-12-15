# CHANGELOG

## 0.2.1 (build 3) - 2026-12-15
- Download moved to a foreground service with a wake lock: it
  keeps downloading with the screen off (David's first run died on
  standby).
- Resumable downloads: HTTP Range requests against the .part file,
  automatic retries, resume on next launch. Bytes already on the
  phone are never fetched twice.

## 0.2.0 (build 2) - 2026-12-15
- Phase 1 quick build: Android chat APK in app-android (Java shell,
  JNI bridge to llama.cpp, in-app GGUF download, streaming chat).
- Diagnostics: step log, native crash last-words marker, Share
  debug log button.
- Host smoke test proved the bridge call sequence against the real
  SOMPOA Q4_K_M model file.
- Galaxy S23 Ultra page: Chris's unit confirmed as the 8 GB model.

## 0.1.0 (build 1) - 2026-12-15
- Phase 0 scaffold: Cargo workspace, 17 core modules and 2 shared
  modules named and placed in flow order.
- Hardware and model fit reference under docs/hardware and
  docs/models, checked 2026-12-15.
- Device rules as data in core/02-model-store/devices.toml.
- Rebuild plan filed as PLAN.md.
