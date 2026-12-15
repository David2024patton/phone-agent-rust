# STATUS

2026-12-15 (build law): David restated hard modularity for this
build (every feature its own module, tiny single-purpose files,
defined interfaces only; violations are defects fixed before the
milestone closes, now a gate in docs/RULES.md) and noted a harness
planning guide is being drafted in parallel. When the guide lands
in this repo it governs the harness build-out order. The parity
rebuild continues on the current plan meanwhile.

2026-12-15 (scope update): David confirmed the end goal is the
full phone harness (ENDGOAL.md, PLAN.md section 10): multi-provider
by design (local GGUF, Anthropic, OpenAI-style, free shelf), his
router as module 18-provider-router, GitHub the first connector
after the parity rebuild. The Rust parity rebuild still lands
first.

2026-12-15: Phase 0 scaffold. The Craft Anything deep study of
ClosePaw and PocketPal is done, the rebuild plan is written
(PLAN.md), and the hardware and model fit reference is checked and
filed under docs/. First target device: TCL NXTPAPER 70 Pro.

2026-12-15 (later): Phase 1 quick build shipped. app-android holds
a working chat APK (Java shell, JNI bridge to llama.cpp, in-app
model download, diagnostics). APK delivered to David in chat; host
smoke proof green against the real model file. On-device TCL proof
pending David's install. Work lives on branch phase1-chat-apk.
