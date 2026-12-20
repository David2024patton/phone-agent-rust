# CHANGELOG

## 0.11.0 (build 19) - 2026-12-20
- Phase 1: the provider system is real. Chat runs over any
  configured provider with streaming, the full conversation
  history, think filtering, and the provider name in the
  meta row. The wire work lives in a new Rust crate,
  core/16-cloud-brain (preset catalog, chat-completions
  request builder, incremental SSE parser, stream session,
  HTTP error classifier, secret redactor, plaintext URL
  rule, /models parser; 47 unit tests plus 4 fixture tests
  against real captured Kilo door output).
- Presets shipped: the AlphaFlux server door (public door
  https://ai.itak.live/v1, tailnet alternate, key
  required), Custom endpoint, Ollama, LM Studio, Kilo free
  and Pollinations free (both keyless), plus OpenRouter,
  OpenAI, Groq, DeepSeek, Together and Mistral as
  custom-style presets with required keys. OpenAI
  (Responses) stays a slot; A2Agent stays unbuilt.
- Add provider sheet works end to end: picker, form (name,
  base URL, masked key field, model field, plaintext
  warning before save, URL refusal with its reason, Test
  connection), confirmation. Test connection asks /models
  first and falls back to a one-word completion; models it
  finds are tappable into the Model field. Edit and Delete
  are real. Keys are Keystore-wrapped in app-private
  storage and masked everywhere.
- The model picker lists live-fetched models per provider
  with favourites and recents across sources. Providers
  screen and Current configuration read the real active
  provider and model. A failed remote turn is stated
  plainly in the chat and a pop-up offers the on-device
  model; there is no silent swap (the router is Phase 2).
- Onboarding gained the external-provider step (skippable;
  a saved provider alone finishes it, and the home gate
  counts a saved provider), and its privacy step now says
  plainly that a connected provider receives what you
  send it.
- Plaintext doors are reachable at the socket level
  (manifest cleartext flag) while the Rust URL rule keeps
  enforcement: https required, http only for localhost or
  tailnet 100.64/10, with a warning in the form.
- Known caveat: Pollinations answers /models, but its
  completion alias is currently refused upstream with a
  400 (their alias fault). Nothing in this release is
  device-verified yet; the first on-device check is
  David's phone. Full record: docs/DRIFT-0.11.0.md.

## 0.6.0 (build 9) - 2026-12-15
- The model menu reads the phone first (David's ask): the
  chooser names the device and its memory, marks the biggest
  model that fits well as Recommended for THIS phone, labels
  tight fits as "may run slow", and disables models the phone
  cannot run. Fit rules are named settings in AppConfig
  (FIT_COMFORT 0.55, FIT_TIGHT 0.75 of total memory).

## 0.5.0 (build 8) - 2026-12-15
- Thinking is an animation now, not text: while the model is in
  its think block the status line cycles "Thinking." dots, the
  think content never reaches the transcript, and the answer
  streams in live when it starts. (ThinkFilter)
- Emoji-safe text path: model pieces and user text cross the JNI
  bridge as raw UTF-8 bytes. NewStringUTF speaks modified UTF-8
  and mangles emoji; the Qwen chat template was never the issue.
  System prompt now invites expressive replies.
- Automatic debug pulses (Telemetry): app start, load, generate,
  and a 60 second heartbeat send a thin JSON pulse (event, app
  version, device, step marker, diag tail; never chat content)
  to our own collector, https://pulse.itak.live/pulse, a small Go
  service in a container on ubuntu-server. Store-and-forward
  queue on the phone when the collector is unreachable. In-app
  "Auto pulse" switch, default on. Settings live in AppConfig.
- Answer budget 512 -> 1024 tokens (the 512 cap cut a reply off
  mid-think on the first live test).

## 0.4.0 (build 7) - 2026-12-15
- First-run flow in the AnythingLLM shape David sent over:
  three plain tier cards (Lightweight 0.8B 0.53 GB, Balanced
  2B 1.28 GB, Powerful 4B SOMPOA 2.71 GB, marked Recommended),
  a confirm box that states the size before anything downloads,
  and a skip door at the bottom ("use the app without one").
- Model catalog (ModelCatalog) with per-model download targets;
  the downloader now takes the chosen model as intent extras.
  A model already on the phone is found and loaded directly,
  so existing installs never see the chooser.

## 0.3.2 (build 6) - 2026-12-15
- Fix: model load moved one step further on the phone and died
  on libc++_shared.so, needed by the JNI bridge (not the engine
  this time). The bridge now links the C++ runtime statically
  (-static-libstdc++ in build.sh).
- Verification lesson applied: readelf sweep of EVERY library
  inside the published APK. All NEEDED entries are now sibling
  libraries or Android system libraries (libc, libm, libdl).

## 0.3.1 (build 5) - 2026-12-15
- Fix: model load died on David's phone with "libomp.so not
  found". ggml was built with OpenMP and Android carries no
  libomp. Rebuilt llama.cpp with GGML_OPENMP=OFF and verified
  with readelf: every shipped library now needs only sibling
  libraries and Android system libraries.
- Published through the new feed (release.sh), first live use of
  self-update. David's log also proved the background resumable
  download: the full 2.7 GB model completed across standby and
  three app restarts.

## 0.3.0 (build 4) - 2026-12-15
- Self-update: the app checks the public feed in
  David2024patton/phone-agent-releases (version.json), downloads
  newer builds in the background with resume, and offers a one-tap
  install (Android still asks the user to confirm). No credential
  inside the app; the source repo stays private.
- Real version numbers now: versionCode 4, versionName 0.3.0,
  stamped by build.sh from app-android/VERSION.
- app-android/release.sh publishes a build to the feed in one run.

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
