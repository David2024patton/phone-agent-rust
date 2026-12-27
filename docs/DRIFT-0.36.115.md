# DRIFT 0.36.115: model pill label (David FIX)

David's fix (2026-12-27 14:45 EST): the header model pill must
stop showing the quant and size. His example format, verbatim:
"Qwen3.5-Local" or "Qwen3.5-API". The pill shows the clean
model name plus Local or API, nothing else.

## What changed

- ModelEntry.pillLabel() is the one shared pill rule, as it
  was before this release: the chat header
  (MainActivity.refreshHeader) and the home header
  (HomeActivity.surfaceHost.modelShortName, through
  HomeSurface) both render it, and a full source sweep found
  no other place composing a pill label. CrewChatActivity has
  no model pill. The fix changed the single shared rule, not
  per-screen copies.
- New shape: cleanName(display name) + "-" + Local or API.
  The separator and the two run words are named constants on
  ModelEntry (PILL_SEPARATOR, PILL_LOCAL_WORD, PILL_API_WORD).
  Local or API is decided by ModelEntry.isRemote, the same
  fact the pill already used.
- cleanName cuts the ".gguf" ending and then repeatedly cuts
  trailing "-segments" while the last segment has a quant
  shape (the existing isQuantSegment: Q4_K_M, Q8_0, IQ4_XS,
  F16, F32, BF16) or a size shape (new isSizeSegment: a
  number ending in B or M, 0.8B, 2B, 35B, 270M, with an
  optional leading A for a mixture-of-experts active size,
  A3B). The first segment that is neither stops the cut, so
  variant words in a name are never eaten, and a name made
  only of quant and size segments falls back to the raw name
  so the pill never reads as a bare run word.
- Worked examples (unit-checked by hand against the compiled
  class before the gates): Qwen3.5-0.8B-Q4_K_M cleans to
  Qwen3.5 (pill "Qwen3.5-Local"), LFM3-Omni-2B-Q4_K_M to
  LFM3-Omni, Qwen3.5-35B-A3B-Q8_0 to Qwen3.5, Llama-3-8B to
  Llama-3, AlphaSi stays AlphaSi (pill "AlphaSi-API").

## What did not change

- The picker card: ModelPickerSheet is untouched, so the
  model's card still shows the full detail (title, size
  text, quant-bearing file identity in the subtitle facts)
  exactly as before.
- Per-reply model stamps (the 0.36.61 ServedStamp surface)
  are a different surface and are untouched.
- docs/PARITY-LEDGER.md is untouched: this is a David fix,
  not a parity ledger item.

## Known edge

- A name whose size segment is not trailing keeps it: the
  catalog's heresy variant file (Qwen3.5-4B-SOMPOA-heresy-v2
  with a trailing Q4_K_M quant) cleans to
  "Qwen3.5-4B-SOMPOA-heresy-v2", because the cut only takes
  suffixes, per David's wording ("without its quant/size
  suffixes"). The quant, which was the trailing segment,
  is gone.

## Gates

( filled in at park time )

## Proof

( filled in at park time )
