# phone-agent-rust

A phone agent that runs its brain on the phone: a local GGUF model by
default, with hands that can work the phone's own apps, fenced by an
approvals system that asks before anything that matters.

Built in Rust. The design takes the best of two open apps studied with
Craft Anything on 2026-12-15: PocketPal AI (the brain: model store,
in-app downloads, local inference) and ClosePaw (the hands: perception,
per-gesture actions, and a safety system with a hard blocked floor).
The full study and plan live in PLAN.md.

## Shape

- `core/` is a Cargo workspace, one crate per module, numbered in flow
  order: a request comes in, the brain thinks, policy decides, hands
  act, the result is checked and remembered.
- `app-android/` is the thin Kotlin shim Android forces on us:
  accessibility service, Shizuku bridge, overlays, mic and speaker,
  screens. No decisions live there; Rust decides, the shim moves.
- `shared/` holds telemetry and diagnostics, used by every module.
- `docs/hardware/` is the device and model fit reference: what each
  device can actually push, with the source for every number. It feeds
  the fit estimator in `core/02-model-store` as data.

## The fit table (short version)

| Device | RAM | Memory pipe | Comfortable ceiling | Speed note |
| --- | --- | --- | --- | --- |
| TCL NXTPAPER 70 Pro (Dimensity 7300) | 8 GB | about 34 GB/s | 4B at Q4 | 4B about 5 to 9 tok/s, CPU only |
| Galaxy S23 Ultra (Snapdragon 8 Gen 2) | 8 or 12 GB | about 68 GB/s | 9B at Q4 on the 12 GB model | 8B est. 8 to 12 tok/s |
| REDMAGIC 12 Pro (Snapdragon 8 Elite Gen 5) | 12 or 16 GB | 84.8 GB/s | 14B at Q4 on the 16 GB model | 8B about 10 to 14 tok/s |
| ROG Ally X (Ryzen Z1 Extreme) | 24 GB | 120 GB/s | 14B at Q4, 20B class MoE | Qwen3.5-4B measured about 25 tok/s |
| ROG Xbox Ally X (Ryzen AI Z2 Extreme) | 24 GB | 128 GB/s | 14B at Q4, 20B class MoE | Same class as Ally X, a step faster |
| PS5 (jailbroken, PS5LM) | 16 GB shared, 11.4 usable | 448 GB/s | 14B at Q4 | Qwen3.5-9B measured 55 tok/s |
| Xbox Series X and S (Dev Mode, xllama) | about 10 GB sandbox | n/a | Small models, CPU | 350M measured 99 tok/s on Series S |

Full detail, per device, with sources: docs/hardware/README.md.

## Status

Phase 0 scaffold: the workspace compiles, every module is named and
placed, no behavior yet. See STATUS.md and TODO.md.

## Rules

docs/RULES.md carries the build law for this repo. Read it before
changing anything.
