# Decision: Alpha83 memory gets an embedder (David's call, 2026-12-27, Inference room)

David picked Google's EmbeddingGemma 2 (unsloth/embeddinggemma-2-GGUF on
Hugging Face) as the embedder for the on-phone memory system. Relayed to
this room to file with the memory module's work. The build is this room's
to schedule; a smoke test runs in the Inference room, results landing in
~/workspace/model-bench/runs/EmbeddingGemma2-smoke_2026-12-27/.

## Why this model

- One shared 768-dim space for text, images, video, and audio.
- Encoders load separately: a text-only memory carries just the 270M
  text part (740M total with vision 170M and audio 300M loaded).
- Vectors truncate to 512/256/128 dims with minimal loss, so the store
  can stay small.
- Built by Google DeepMind for on-device use; runs as GGUF in the
  settled llama.cpp local engine.
- Handling rule from the model card: never run it in float16 (silent
  degradation). Q8_0 or bf16/fp32 only.
- Runners-up, for the record: Qwen3-Embedding-0.6B (best text-only
  scores, about 609 MB at Q8, no multimodal), granite-embedding:30m
  (featherweight floor).

## The design it slots into (settled in the Inference room)

- One SQLite memory store per Pro, inside the harness's memory module.
- Every fact carries a trust stamp (user said it / tool proved it /
  agent inferred, unverified), a passport (chat, run, model, source
  turns), and a supersedes pointer. Nothing silently overwritten.
- Retrieval fuses three arms: SQLite full-text keywords, the copied
  trigger/pin system, and vector search over the embedder's output,
  with time-aware ranking.
- An extraction pass runs on idle or charging: local model offline,
  AlphaSi through the door when online. Add-only.
- Crew scope mirrors the Cortex lanes in miniature. Sync to David's
  server is an optional named setting, private lane only.

## Background, in David's framing

He wants the harness agents to always remember. The two copied systems
(core memory file plus topic files; universal memory with folders,
triggers, pins, receipts, memory map) are local and keyword-only with
no extraction pass. Mem0 showed the missing pieces: automatic fact
extraction after conversations plus fused retrieval (meaning, keyword,
entity) with time ranking. Cortex already does extraction with trust
stamps and passports, but Cortex is the shared verified library and
holds nothing personal by his rule, so the phone memory needs its own.

## Scheduling note

Backlog for the memory module, to be cut into releases in sweep order
behind the current landing chain. Not a lane change for the running
campaign. First step when scheduled: read the smoke test results below,
then the text-encoder integration behind a named setting, per build law.

## Smoke test results (Inference room, 2026-12-27; run record:
## ~/workspace/model-bench/runs/EmbeddingGemma2-smoke_2026-12-27/header.md)

- Repo inventory (unsloth/embeddinggemma-2-GGUF): 9 GGUF files, 4.58 GB
  total. Text model, one complete file per quant: BF16 and F16 at
  557,950,240 B each, Q8_0 309,855,520 B, UD-Q4_K_XL 175,673,856 B,
  UD-Q5_K_XL 210,055,680 B, UD-Q6_K_XL 248,812,032 B. Projector: mmproj
  in BF16 (982,074,880 B), F16 (980,895,232 B), Q8_0 (554,821,120 B).
- The text-only set is ONE file: embeddinggemma-2-Q8_0.gguf, 295 MiB,
  now at /mnt/models/embeddinggemma-2/ on ubuntu-server, SHA-256
  6f1bd4ac6c5df7444f9cca7ca36cafe6cfa34cd6f49fefb1e0b4be8143aed8bc.
- Load proof: the existing bench llama.cpp build (llama-nano-2026-12-21)
  loaded it with no architecture complaint, --embedding --pooling mean,
  CPU-only, vectors at 768 dims, launch to health about 5.2 s. No fresh
  engine build needed.
- Retrieval check (card prefixes: "task: search result | query:" on
  questions, "title: none | text:" on facts): 4 of 4 top-1 correct at
  768 dims AND 4 of 4 after truncation to 256 dims with
  renormalization. Winner scores 0.883/0.901 (coffee), 0.921/0.937
  (birthday), 0.864/0.877 (UI theme), 0.883/0.889 (sport), given as
  768d/256d. The 256-dim storage setting in the design is proven safe
  on this sample.
- Speeds and footprint (server CPU, fact-length inputs): warm embeds
  about 170 to 360 ms each, first cold call 1,008 ms; peak resident
  memory of the text-only load about 613 MiB at default context.

## Two design notes from the test

- Separability correction: in this repo the vision and audio encoders
  are NOT separate files. They ship fused as one combined mmproj (three
  precision variants). The loading choice is text alone (single GGUF,
  no mmproj) or text plus both senses together. If multimodal memory
  is ever fetched, mmproj-BF16 is the safe projector file. (This
  corrects the "encoders load separately" framing in the decision
  section above: the text encoder is separate; vision and audio are
  fused together.)
- Ranking caution: wrong facts still scored 0.53 to 0.80 cosine. The
  memory layer must rank by relative order among candidates, never by
  an absolute similarity threshold. Bake that into the retrieval module
  from the start.
- Precision rule reconfirmed: the F16 files (text and mmproj) carry the
  card's silent NaN/degradation risk. Q8_0 and BF16 are the safe files.
  The harness's model auto-download should fetch Q8_0 for text.

## Backup design (worked through with David, Inference room,
## 2026-12-27; his ask: backup from a normal person's phone to Google
## Drive, a Doc, a Spreadsheet, something simple)

- The memory is one SQLite file per Pro, so the backup unit is one
  file. Backups are snapshots, never the live file: the app uses the
  database's own snapshot command (VACUUM INTO / online backup) to
  write a clean closed copy while the app runs, then wraps it in a
  package: the database plus a manifest (owner, date, fact count, app
  version, schema/format version, checksum) so a restore can verify
  integrity before loading.
- The package is encrypted before it leaves the phone, same
  encrypted-backup pattern the copied app already ships for settings,
  with a recovery phrase the user writes down.
- Off-phone roads: (1) a Back up now button plus automatic backup on
  the same idle-and-charging trigger as the extraction pass, uploading
  to a folder in the user's own Google Drive under their own Google
  sign-in; (2) an Export button handing the package to Android's
  standard share sheet, so Drive, email, or anything else the person
  already uses works with zero integration.
- Restore: fresh install, sign in, pick the backup, checksum verifies,
  memory loads. Schema version in the manifest keeps old backups
  loadable.
- Human-readable layer: an export to a Google Sheet, one row per
  memory (fact, folder, trust stamp, date learned, what it
  superseded), for reading, searching, and peace of mind. The Sheet is
  a window, never the restore source and never two-way synced; the
  database package is the truth.
- Safety rules: never sync a live database file through Drive file
  sync (corruption risk); always snapshot, close, upload. All backup
  behavior is named settings per David's law: auto-backup on/off,
  copies to keep, Wi-Fi only, charging only, destination. Destinations
  are a small plug-in set: Google Drive default for normal users,
  file/share export always available, David's own server as an extra
  private option.
