# DRIFT 0.36.10: the documents release

David's orders of 2026-12-22: the harness carries a
built-in document parser (20:57 EST), both engines,
the parser AND the sceptre OCR (20:59 EST), and it
must also MAKE PDFs (21:03 EST). The build finished
whole and stopped at the old feed size cap per his
rule; on 2026-12-23 he ruled, verbatim: "Raise the
cap to 140 MB and ship it as built." This release is
that ruling carried out, plus everything the stop
left undone: the shell wiring, the proof drives,
and this record. It lands on phase1-chat-apk
directly, as the releases before it did; the pull
request landing flow starts with 0.36.11.

## The cap raise

The feed APK cap was 104,857,600 bytes. It now
stands at 140 MiB, 146,800,640 bytes. The documents
module measured 133,777,386 bytes built whole; the
finished release APK is 133,797,866 bytes, which
leaves 13,002,774 bytes of headroom under the new
cap.

The cap lives in the release tooling, as it always
did: `FEED_APK_MAX_BYTES` in app-android/release.sh,
with the history and David's 2026-12-23 call written
beside it, enforced before anything uploads (an APK
over the cap stops the release with a plain message
and nothing is sent). The strip-step comment in
app-android/build.sh names the same value. No
01-config setting was added: the app config never
carried the cap, it is a publishing discipline, not
an app behavior, and a dead config key would repeat
a law-audit finding. DRIFT-0.36.8 recorded that the
server door had removed the reason for the old
GitHub limit and that the limit stayed as discipline
until a later release raised it on purpose; this is
that raise.

## What shipped

One documents module, core/27-documents
(pa-documents), one engine per job, per the roster
the evidence picked (extractor benchmark and the
read, write, and OCR spikes, all of 2026-12-22/23):

- pdf-inspector classifies only (detect mode); its
  extraction is never used.
- unpdf with default features off extracts text and
  embedded page images (95 crates, zero C
  dependencies, the only candidate that extracts
  page images).
- sceptre with the tract backend is the only OCR.
- oxidize-pdf writes PDFs, and nothing else writes.

The routing rule: a page reaches OCR only when the
classifier marks it AND the extractor found no text
on it. A marked page with no extractable image
refuses the whole import in plain words
(DocumentError::PageUnreadable). A
password-protected file refuses with
DocumentError::PasswordRequired. No page renderer
ships; scanned pages reach OCR as their embedded
images.

Shell wiring completed in this release (the stopped
build had left it undone):

- The Pal editor's knowledge import routes by kind:
  text files keep the exact previous path and caps;
  PDFs go through nativeExtractDocumentText;
  photos go through nativeOcrImage. Extracted text
  rides the same Pals knowledge store, so the KG1
  caps (8 files, 32,000 chars each, 96,000 per Pal)
  and the citation path (passages 1,400 chars
  stepped by 1,200) work on PDF text unchanged.
  The picker offers text, PDF, and image files.
- MakePdf joins the workspace tool family as its
  sixth tool (core/25-tools-workspace): class
  world-acting, its own named switch
  (tool_workspace_make_pdf_enabled, default off),
  approval-fenced exactly like Write, arguments
  shaped into the documents module's one spec JSON.
  The generation surface covers title and author
  metadata, headings, paragraphs, bullet lists,
  simple tables, and page breaks, at the named
  write defaults (documents_write_page_size,
  documents_write_margin_points,
  documents_write_base_font_points).
- The OCR models (CRAFT detector 83,060,718 bytes,
  English recognizer 15,137,937 bytes; 98,198,655
  together) auto-download in the background after
  install: OcrModels.java provisions them on app
  start, verifies each file's SHA-256 against the
  settings pin before trusting or keeping it, and
  retries quietly on first need. They are never
  embedded in the APK. There is no OCR switch:
  built-in capabilities are simply part of the
  harness, per David's 2026-12-22 correction.

JNI surface: nativeExtractDocumentText and
nativeWritePdf (from the stopped build), plus
nativeDocumentsConfigJson and nativeOcrImage
completed here.

## Defect found by the proof drive, and fixed

The first scanned import on the emulator failed:
"The page image could not be staged for OCR:
Permission denied (os error 13)". The JNI layer
staged OCR temp images in the process temp dir,
which on Android resolves outside the app sandbox.
The fix stages them in a `stage` folder inside the
OCR models directory, which the shell owns
(app-core/src/documents_jni.rs, stage_dir). The
module's own design already said the caller owns
the temp dir; the caller was handing it the wrong
one. Rebuilt, reinstalled, and the staging then
worked (the staged page image was pulled from the
device and inspected: the exact page, 1700x2200).

## Proof (emulator, captures 303 to 311)

The rig is the AVD on ubuntu-server; the model is
the scripted stub door on the rig's Custom endpoint
provider, as in the 0.36.7 knowledge proof.

- 303 and 304, the text PDF: a hand-built notes.pdf
  (four lines, the workshop door code 4815 among
  them) imported into a new Pal's knowledge through
  the picker; the editor lists "notes.pdf (144
  characters)". In chat, the stub called
  search_agent_knowledge and answered with the
  retrieved passage and the citation "[notes.pdf,
  passage 1]". The wire bodies are saved beside
  capture 304.
- 305, the password refusal: the module's encrypted
  fixture imported with no password shows "This PDF
  is password protected and the password we have
  does not open it. Import it again with its
  password. Nothing was added."
- 306, the no-image refusal: a vector-only page
  shows "Page 1 needs OCR but has no extractable
  image, so this page cannot be read yet. Nothing
  was added."
- 307, MakePdf: with the tool enabled on the Tools
  screen, a Code run asked "Make a PDF report in
  the workspace"; the approval sheet ("Run
  MakePdf?", rung Confirm risky actions) was
  allowed once, and the run wrote report.pdf,
  5,310 bytes, into the workspace. The file pulled
  from the device starts %PDF-1.7.
- 308, the round trip: report.pdf imported into
  the Pal's knowledge (199 characters extracted)
  and a chat question answered with the generated
  PDF's own text (title, heading, both paragraphs,
  the bullet list, and the table) and the citation
  "[report.pdf, passage 1]". Matching text, both
  directions, through the shipped surfaces.
- The OCR models themselves: on the first launch
  of the release build they downloaded in the
  background and verified; the files pulled from
  the device hash to the settings pins exactly
  (detector 159f5ffe..., recognizer 29ef336a...).

## The OCR recognition gap, stated plainly

Recognition did NOT complete on this emulator.
Two full imports of the scanned fixture ran the
engine end to end (the staged page image on the
device is the exact page; the app's memory climbed
from a 124 MB baseline to peaks of 2,413,255 KB at
canvas 2560 and 2,436,712 KB at canvas 1280, TOTAL
PSS, captures 309 and 310) and came back with no
text, at both canvas sizes, with no error logged.
The app was never killed; the 4 GB guest held.

The cause is isolated, not guessed. The identical
module code (pa-documents itself, release profile),
the identical fixture, and the identical model
files (pulled from the device, hash-verified) run
natively on the server return the full page text
in 63.8 seconds: "Workshop notes / The workshop
door code is 4815. / The spare key hangs on a hook
inside the paint cabinet: / Order more nitrile
gloves before Friday:" (capture 311, the probe
log; the recognizer renders two line-ending periods
as colons, a CRNN punctuation habit also present in
the sceptre smoke run on this VM, which read the
same staged page image with all four lines at 0.78
to 1.00 confidence). The emulator is an x86_64 host
running the aarch64 app through ARM translation;
tract's arithmetic under that translation is the
one link that differs, and it is the link that
returns nothing.

So: the OCR pipeline is proven at every step this
rig can reach (download, verification, extraction,
staging, engine run, memory envelope), and the
recognition step itself is proven on native
hardware through the module's own code. Recognition
on a real ARM device is the closing proof and it
belongs to David's phone, the way the other
PHONE-PROOF items ride in the parity ledger. It is
recorded here as an open proof, not papered over:
on the phone, import a scanned PDF into a Pal and
the knowledge should land with characters counted,
the way the text PDF does in capture 303.

Memory, for the record: peak observed on the
emulator was about 2.3 GiB PSS during a scan import
(the host spike peaked near 3.5 GiB; the canvas
setting exists for this and is named
documents_ocr_canvas_size). On an 8 GB phone that
fits, but it is the number to watch on the first
real-device run.

## Build note

The release APK was built on ubuntu-server with the
identical build.sh, following the measurement
build's precedent: this VM OOM-killed the fat-LTO
link three times during the stopped build. The
publish therefore ran release.sh's publish and
verification steps against the verified server-built
APK (the script's own build step is the part that
cannot run here); the substitution is recorded
here, not hidden. The server's stable toolchain is
Rust 1.99.1 against this VM's 1.100.0; both compile
the tree, and code size could differ slightly
between them.

## Gates

1,126 workspace tests passed, 0 failed (1,112 at
0.36.9; pa-documents carries 11, pa-tools-workspace
45 including the MakePdf round trip). Clippy clean
apart from the pre-existing per-crate manifest lint
notes and the one pa-pals style suggestion that
predates this build; fmt clean. Readelf sweep
clean: six libraries, the same set as 0.36.9, every
NEEDED entry a sibling or an Android system library.
Signer SHA-256 175b1863, unchanged. No-secret grep
over the change set clean; no em dashes in the new
prose. Final APK 133,797,866 bytes against the new
cap of 146,800,640. Feed verified over HTTPS
against the published APK (version.json fields,
byte count, sha256, and the full download check).
