# DECISIONS

This file is a pointer now, with the still-in-force decisions
from the old file kept here in plain words because some of
them are recorded nowhere else in this short form.

Where decisions live now:

- `docs/HARNESS-PLAN.md` carries the working plan and the
  build law each phase runs under.
- `docs/PARITY-LEDGER.md` carries the parity decisions, item
  by item, against the original app.
- `docs/campaign/` carries per-release decision notes in each
  release's landing state file.
- The `docs/DRIFT-<version>.md` files carry the per-release
  drift decisions: where this app departed from the original,
  and why, release by release.

## Decisions still in force (2026-12-15, substance preserved)

1. Rust core, thin Android shell. The engine and all decisions
   live in Rust. Android-only powers (accessibility, the
   privilege bridge, overlays, microphone, speaker, screens)
   live in the Android shell, which carries out what Rust
   decides. The shell on the shipped app is Java. Reason: Rust
   matches C++ speed with no garbage collector pauses, and it
   is the owner's stack.

2. llama.cpp does the math. The model math stays llama.cpp,
   called through the hand rolled Rust FFI in
   `core/04-inference`. Nobody rewrites those kernels. The app
   language was never the speed lever; kernels, quant format,
   and memory bandwidth are.

3. Mainline llama.cpp on the phone, not the desktop fork. The
   owner's rdna-boosts fork is tuned for the desktop RX 7900
   XTX and is pinned to a base that predates the newest Qwen
   models. The phone build tracks mainline llama.cpp, pinned
   at commit 4530d1c, the build the phone app is proven
   against.

4. Local brain by default, cloud optional. The local model is
   the default brain. A cloud key is an option behind the same
   surface (`core/16-cloud-brain`), never a requirement.

5. Design sources. ClosePaw for the hands and the safety
   system, PocketPal for the brain and model handling, per the
   study in PLAN.md. Their accounts, purchases, and hub
   features are not carried over.
