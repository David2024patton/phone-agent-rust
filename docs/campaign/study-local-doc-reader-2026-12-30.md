# Study note: a long-document reader inside Alpha83 (2026-12-30)

Status: feasibility note only. No build ordered. Filed from the Inference room's
work at David's question on 2026-12-30: can the long-document reader being
built for his server also ship locally inside Alpha83?

## Background

A server-side document reader service is being built (ingest a document once,
extract text, numbered chunks, outline, search, and a chunk-by-chunk notes pass
with citations), after a whole-document-in-one-prompt request starved at a
1,024 token output cap and returned empty through the door.

## Feasibility answer

- The reader itself is plain code, not a model feature: extraction, chunking,
  outline, keyword search, and a per-document chunk store fit Alpha83's crate
  grid as one more module with its own socket.
- The model passes (notes digest, answering from chunks) follow the existing
  road pattern: a named setting like TRANSCRIPTION_ROAD, with on-device, door,
  and auto choices. On-device on TCL-class hardware (2 to 4B local model,
  roughly 10 tok/s) makes a full 100-page map pass a background job, not an
  interactive one; the door road uses AlphaSi when online.
- Named gaps: scanned-image PDFs need the OCR road; complex PDF layouts parse
  weaker in pure Rust than in the server stack; the chunk store and citations
  shape should match the server service's so documents and answers move
  between phone and server without rework.

## Scheduling

If David orders it later, it slots as a bounded job or a campaign module on
his word. Nothing starts from this note.
