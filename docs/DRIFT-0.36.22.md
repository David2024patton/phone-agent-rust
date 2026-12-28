# DRIFT 0.36.22: Any file attach is real in chat

## What David found

On his phone on 2026-12-24, David opened the attach flow and
hit the "Any file" page: a stale placeholder card reading
"Arrives with Phase 6. Attaching files for the model to read
arrives with tools in Phase 6." His verdict: "Negative. You
can't upload files." He was right. Phase 6 shipped long ago
and the page never became real.

## Audit (Step 1, before building)

What was stubbed: exactly one thing. The plus sheet's "Any
file" row (PlusSheet.java) opened SlotActivity with the stale
Phase 6 text. That text is deleted; the row is a live attach
row now. No other attach entry carried the stale file-attach
text. (The Schedule message row and the Terminal rows still
carry Phase 6 slot text; those are different features and
are out of this release's scope.)

What already worked: the Photo and Audio rows (system
picker, MediaFiles copy and config checks, pending chips,
ChatRunner.sendMedia into the on-device omni media path),
and the Pal knowledge import in PalEditActivity, which
routes a picked file by kind: text read directly, a PDF
through the documents module (nativeExtractDocumentText,
OCR for scanned pages), a photo through OCR
(nativeOcrImage), each under the documents import cap.

Parity ledger: no row covered chat file attachment. The
2026-12-22 sweep folded the plus sheet's slot rows into its
honest-slot divergence notes, and row P2 (closed 0.36.9)
covered Settings rows only, so the composer row was never
ledgered. This release adds row P6 for it and closes it.

The original's shape (study source: FileAttachments.kt,
ChatViewModel.importAttachment, AttachmentReadiness.kt,
strings.xml): an any-file picker; an image goes to the image
path under a 64 MB cap; a PDF's text is extracted (its own
extractor, 30 pages, 32,000 chars); a text-like file (mime
text/*, a named set of text mimes, or a known text
extension) reads inline under a 32,000 char cap, a NUL byte
marking it not text; any other file in Chat refuses with
"Use Code for this file. Chat can read images, text files,
and PDFs with extractable text." The content rides inline
in the stored user message as a headed fenced block,
"[Attached file: name (mime, size)]" plus a language-tagged
fence, appended after the user's words, and the bubble
folds the blocks back into chips for display. Imports carry
READING, FAILED, TOO_LARGE, and UNSUPPORTED states, and
sending waits for them.

## What was built

One for one with that shape, on the existing engines:

- PlusSheet: the Any file row is an attach row with the new
  kind MediaItems.KIND_FILE. Its gate is the attachments
  master switch only: a file's content rides as text, so any
  serving model, local or remote, can read it. The image
  and audio gates are unchanged.
- FileImporter (new): the pick routing. A photo joins the
  existing photo path untouched (the sheet's image gate
  speaks first, then MediaFiles copies and checks). A PDF
  goes through the documents module on the knowledge
  import's exact pattern (bytes under
  documents_import_max_bytes, the module's plain reason
  verbatim on refusal, the scan wording when the OCR models
  are still downloading), its text cut at the 32,000 char
  inline cap. A text-like file reads as UTF-8 under the
  same cap, a NUL byte refusing it as not text. Anything
  else refuses: "Chat can read text files and PDFs with
  readable text. This file is neither, so it was not
  attached." Every refusal is the app's plain popup box.
  An attached file is copied into the draft chat-media
  folder through MediaFiles, so its pending item has the
  same shape as a photo or a clip and moves into the
  thread folder at send time the same way.
- FileAttach (new): the original's block shape and display
  fold: the header line, the language-tagged fenced block,
  the message suffix builder, and splitForDisplay, which
  folds the blocks out of bubble text (the chips below the
  bubble, rendered from the message's media record, name
  the files). ChatLog applies the fold to user bubbles.
- ChatRunner: a send with files stores the user's words
  plus the file blocks as the user message, so the content
  rides in history to any model and later turns keep it;
  the title and the live bubble keep the user's own words.
  The engine media shape (MediaItems.toEngineJson) now
  carries only image and audio kinds, so a file-only send
  runs the plain text path, and resendLastUser takes the
  media path only when the engine shape is non-empty (a
  file-only resend no longer falls into the media path and
  its on-device-only refusal).

## Deliberate differences from the original

- Refusal wordings never send the user to Code for a file:
  our Code threads refuse attachments today (the existing
  "Attachments need a plain chat" popup), unchanged by this
  release. The original's Code mode copies unreadable files
  into the workspace for its shell tools; that is a Code
  feature, not built here.
- PDF text comes from the documents module, not a
  shell-side extractor, so the original extractor's 30 page
  cap does not apply; the 32,000 char inline cap still
  bounds what rides in a message, and scanned PDFs gain
  OCR, which the original's chat extractor did not do.
- The original resolves imports asynchronously with a
  READING tray state and blocks sending until they settle;
  ours imports on the pick's background thread and only a
  settled file (or a refusal popup) reaches the composer,
  so there is nothing pending to wait for at send time.
- An attached file also keeps a copy in the chat-media
  folder (the original keeps chat files only as message
  text), because our attachment record is one shape for
  every kind.

## Proof

Emulator drives on a dedicated instance (AVD clone
"harness22" on ubuntu-server, port 5560, stood up for this
lane under David's 2026-12-24 direction so the shared
"harness" AVD and the other lanes' drives stayed
untouched). Installed build verified by dumpsys before
capturing: versionCode 66, versionName 0.36.22. The serving
model was a scripted stub door (scratch/stub_03622.py,
reached at localhost:18222 through adb reverse) whose
replies can only name a file's code if the code rode in the
request body; every request body is logged verbatim.

- Plus sheet (capture 496): Photo and Audio keep their
  on-device-only blocker under a remote model; the Any file
  row carries no blocker and no stale text.
- Text file (captures 497 and 500): vault-note.txt picked
  in the system picker, chip "File: vault-note.txt" over
  the composer; sent with "What is the vault code in the
  file I attached"; the answer names the file's code,
  EMBER-4177. The logged request body carries the user's
  words plus "[Attached file: vault-note.txt (text/plain,
  211 B)]" and the fenced file text. The bubble shows only
  the user's words with the named chip under it.
- PDF (capture 501): hangar.pdf the same way; the answer
  names COBALT-2291; the logged body carries "[Attached
  file: hangar.pdf (application/pdf, 696 B, 1 page)]" and
  the documents module's extracted text in a text fence.
- Oversize refusal (capture 502): big-notes.txt (40,062
  bytes) refuses in a plain popup box: "File is too large.
  This text file is too large to read in chat. Attach a
  smaller file."
- Unsupported refusal (capture 503): blob.zip refuses in a
  plain popup box: "That file cannot be attached. Chat can
  read text files and PDFs with readable text. This file
  is neither, so it was not attached."
- Restored thread (capture 504): after a force-stop and
  relaunch, both sent messages render from storage with
  their named chips and folded text.

Gates on the branch tree: cargo test 1,323 passed, 0
failed; clippy exit 0; fmt exit 0; full-tree javac exit 0.
Server proof build: APK 134,256,618 bytes (cap
146,800,640), signer SHA-256 begins 175b1863, readelf
sweep clean (six libraries, NEEDED entries only siblings
plus libm, libdl, libc).

## Honest gaps

- One drive incident, self-inflicted and recovered: the
  cloned AVD carried the 0.36.21 lane's doctored proof feed
  in its app data, and an update popup from that feed was
  confirmed by a mistimed tap during setup, which replaced
  the installed 66 build with a 65 build mid-setup (caught
  when the stale slot page appeared; dumpsys showed
  versionCode 65). The feed address in this instance's
  settings was restored to the real door, the 66 build was
  reinstalled and re-verified by dumpsys, and every proof
  drive above ran on the verified 66 build. The shared AVD
  was never touched.
- A photo picked through Any file takes the photo path and
  so still needs the on-device omni model, exactly like
  the Photo row; with a remote model serving, the sheet's
  image refusal speaks for it. OCR of an image file picked
  through Any file is not offered (the knowledge import's
  OCR route is unchanged); that matches the original, whose
  chat image path is the vision path, not OCR.
- The stub door proves the content reaches the model on
  the wire and is used; it is not a real model's reading
  comprehension. The shape is the same one every remote
  chat in this app already rides.
