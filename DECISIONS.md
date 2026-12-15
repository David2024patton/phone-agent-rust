# DECISIONS

## 2026-12-15: Rust core, thin Kotlin shim
The engine and all decisions live in Rust (about 80 percent of the
app). Android-only powers (accessibility, Shizuku, overlays, mic,
speaker, screens) live in one thin Kotlin module that carries out
what Rust decides. Reason: Rust matches C++ speed with no garbage
collector pauses, and it is David's stack.

## 2026-12-15: llama.cpp does the math
The model math stays llama.cpp, called through the llama-cpp-2 Rust
bindings. Nobody rewrites those kernels. The app language was never
the speed lever; kernels, quant format, and memory bandwidth are.

## 2026-12-15: mainline llama.cpp on the phone, not the rdna fork
David's rdna-boosts fork is tuned for the desktop RX 7900 XTX and is
pinned to a base that predates the newest Qwen models. The phone
build tracks current mainline llama.cpp.

## 2026-12-15: local brain by default, cloud optional
The local model is the default brain. A cloud key is an option
behind the same surface (16-cloud-brain), never a requirement, and
ClosePaw's cloud-only design is the thing being corrected.

## 2026-12-15: design sources
ClosePaw for the hands and the safety system, PocketPal for the
brain and model handling, per the Craft Anything study in PLAN.md.
Their accounts, purchases, and hub features are not carried over.
