# 12-approvals

The safety fence: the permission ladder, the app tiers with the BLOCKED floor, standing answers, the approval log, and the policy engine. Design taken from ClosePaw's safety system, the best part of either source app.

Phase 7 steps 1 to 4 are landed. The engine is transport-free and clock-free: the current time is always an input parameter, never read from the system, and the crate depends only on serde and serde_json. Settings reach it as plain parameter structs (`ApprovalsConfig`), never through the config crate.

## The pieces, one job per file

- `rung.rs`: the four rungs (Confirm everything, Confirm risky actions, Full auto, Full access) with plain-words labels and blurbs. Unknown stored values clamp to Confirm risky, with the clamp written into a notes list by `from_u32_noted`. The Full access blurb carries the warning that some things always ask.
- `class.rs`: `ActionClass`, mirroring the agent loop's tool classes with identical wire words.
- `fingerprint.rs`: `payload_fingerprint`, a stable FNV-1a 64 hash over the canonicalized JSON (object keys sorted recursively) of tool plus arguments, plus the recipient (first of to, address, recipient, package, app, url, target; a URL counts as its host only). The hash is a change detector, not a security boundary.
- `floor.rs`: the bundled data tables. The BLOCKED floor (banking, authenticator, crypto packages) rides app updates and can never be softened. Plus the category keyword segments and the known list.
- `tiers.rs` and `tierbook.rs`: `AppRef`, `Tier`, and `TierBook`. Tier order: bundled floor first, then David's override, then a category guess (BlockedCategory), then the known list, else Unknown. `set_override` refuses any floor package in plain words.
- `tier_store.rs`: persistence for David's overrides, in the Pals store pattern (missing or corrupt reads as empty plus notes, temp file and rename on save). Stored overrides naming a floor package are dropped with a note.
- `standing.rs` and `standing_store.rs`: standing answers, scoped to app, tool, payload hash, and recipient, with optional expiry. An expired answer does not match; a changed recipient or payload does not match, so the caller asks again. Answers can be listed and revoked one by one.
- `record.rs` and `log.rs`: `Decision`, `ApprovalRecord`, and the append-only `ApprovalLog` store.
- `nonwaivable.rs`: the closed non-waivable list (blocked floor, location ask, memory confirm, playbook install). These ask at every rung, Full access included, and never take a standing answer.
- `decide.rs`: `decide`, the pure policy function, plus `AskRequest`, `AskPrompt`, `Verdict`, and `auto_continue_class`. Check order: floor deny (proof "refused"), category deny (proof "refused", with the guess wording and David's re-tier path), non-waivable ask, standing answer (a standing deny carries proof "denied"), unknown app ask, then the rung rules by class. Prompt text is built here so the wording lives in one place.
- `store_io.rs`: the shared file plumbing for the three stores.

Auto-continue: `auto_continue_class` is true only for ReadOnly and PhoneRead with no non-waivable marker. DraftIntent opens another app, NetworkRead leaves the device, WorldActing changes the world, and Sensitive is sensitive, so those wait for a real answer, timer or no timer.

Still to come with later phases: fencing the tool registry (Phase 7 step 5), the on-phone prompt surface and permissions sheet (app-android), and masking blocked apps in perception (Phase 8).
