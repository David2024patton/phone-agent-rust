# DRIFT 0.36.108: KG43 disposition, version-bound partial downloads

## What was ordered

Parity ledger KG43, disposition by reading: "Version-bound
partial downloads were our incident and fix; the original
never had the mixing hole, and ours now exceeds it on
resume." Record: DRIFT-0.32.0. Read both sides first, then
close the item only if the reading supports it, build
exactly the gap if reading finds one, or mark a remainder
PHONE-PROOF if part can only settle on David's phone.

Outcome: already satisfied, with evidence. This is a
records-only release. No code was written and no code was
needed. No part of this row is phone-only: the mixing hole
and its fix are deterministic file and byte-count behavior,
pinned by the downloader engine tests named below.

## The incident, restated from DRIFT-0.32.0

On 2026-12-21 a partial download of the 0.29.0 update
(about 57 MB in a shared, unversioned `update.apk.part`)
was resumed by the 0.31.0 update download. The 0.31.0 tail
was appended to the 0.29.0 head, the mixed file's final
length exactly equaled the expected byte count, the size
gate passed, and Android refused the corrupt interior at
install. A second latent gap: with an expected byte count
of 0 (unknown), a clean stream end was treated as success.
The 0.32.0 fix bound the part file to its update, refused
unknown sizes, discarded oversized parts, and added a
parse, package, and (later, with NG34) fingerprint and
signer verification before install. KG43 stayed OPEN as
the ledger record of that divergence from the original.

## The original, read this cycle

Source: `source/androidharness`, file
`app/src/main/java/com/androidharness/app/data/update/UpdateManager.kt`,
function `download(release)` (lines 161 to 192).

- One fixed pair of names for every release:
  `pending-update.apk` and `pending-update.apk.part` in
  the update folder. The names carry no version and no
  byte count.
- No resume at all. The download opens
  `java.io.FileOutputStream(partial)` in its truncating
  form, with no append flag and no Range header anywhere
  in the function, so every attempt starts the part file
  from zero. A stale part can never be resumed into a
  later release, because nothing is ever resumed. That is
  why the original never had the mixing hole: the hole
  needs a resume, and the original has none.
- The `finally` block deletes the part file after every
  download, success or failure.
- Completion checks, for comparison: the read count must
  be positive, must equal the response content length
  when one was sent, and must equal the release's
  published byte count when that is positive; the SHA-256
  of the downloaded bytes must match the release's
  published digest when one was published; only then is
  the part renamed to the final name.
- A tree-wide search for `.part` in the original's main
  sources found no other update download path. The other
  `.part` names are unrelated temp files (an audio cache
  temp and an android.jar temp), and the storage scanner
  merely lists model `.gguf.part` files.

## Ours, read this cycle, file by file

### app-core/src/download_jni.rs, run_update_download

- The part name is version-bound:
  `update-{version_code}-{expected}.apk.part`, built from
  the feed's version code and expected byte count passed
  through `Core.nativeDownloadUpdate` (Core.java declares
  the same three-argument shape; Updater.java passes the
  feed's versionCode and bytes).
- Provenance sweep before the download: every other file
  in the updates folder whose name starts with `update`
  and ends with `.apk.part`, including the old unversioned
  `update.apk.part`, is deleted, each with a diagnostics
  line naming the file and its byte count ("discarded
  stale part ... from an earlier update"). Bytes from an
  earlier update therefore cannot sit in the resume path
  of a later one even before the name binding is counted.
- The final file is the fixed `updates/update.apk`; the
  part reaches it only through the engine's exact-size
  rename below.

### core/03-downloader/src/engine.rs, download_update

- Unknown size is refused: `expected_bytes == 0` returns
  `DlError::Incomplete` with a log line before any byte
  moves. An update is never declared ready without an
  exact known size. (The original, by contrast, tolerates
  an unknown published byte count and falls back to the
  content length; ours is stricter here.)
- A part longer than the expected size cannot belong to
  this download: it is discarded, logged, and the
  download restarts from zero.
- A part at exactly the expected size ends the loop; a
  part short of it resumes (below). After the attempts,
  any final length other than exactly `expected_bytes`
  is an error, never a rename.
- Attempts and sleeps are the named settings
  `update_max_attempts` and `update_retry_sleep_ms` in
  core/01-config; nothing is hard coded in the engine.

### core/03-downloader/src/transfer.rs, download_once

- The resume itself: a request with `have > 0` carries a
  Range offset, re-issued on every redirect hop. Status
  206 appends at offset `have`; status 200 (the server
  ignored the Range header) truncates the part and
  restarts the transfer from zero, so a non-range reply
  can never be spliced onto a partial head. Any other
  status is an HTTP error.

### app-android UpdateState.java, partFile and deriveDone

- The shell mirrors the same version-bound name,
  `update-{versionCode}-{totalBytes}.apk.part`, and
  derives the displayed done count from that exact part
  file (or the final file in full). The progress surface
  therefore cannot read a different update's part as this
  update's progress.

### app-android Updater.java, the gates around the download

- Before downloading, the update is refused outright
  when the feed gives no SHA-256 fingerprint, and
  refused when the feed gives no byte count
  (`bytes <= 0`). Both refusals are recorded and shown in
  the plain popup shape.
- After the download, `verifyUpdateFile` runs before
  anything is offered for install: length equals the
  feed's byte count, SHA-256 equals the feed's
  fingerprint, the package manager parses the file, its
  package name equals this app's, and one of its signing
  certificates must be one of this app's own (checkSigner,
  including signing history). On any failure the file and
  every leftover part are deleted and nothing installs.
  The same verify runs again at the top of install.

## Behavior by behavior

| Behavior | Original | Ours | Verdict |
| - | - | - | - |
| Part file name | One fixed name for all releases | Bound to version code and expected byte count | Ours ahead: a part is identified with its one update |
| Stale part from another update | Truncated at open, deleted in finally | Deleted by the pre-download sweep with a diagnostics line, and its name can never match the current part | Ours ahead |
| Resume across attempts | None; every download starts from zero | Range resume of this update's own part, in-attempt and across calls | Ours exceeds, as the ledger row says |
| Server ignores Range (200 on a resume) | Not applicable, no resume | Part truncated, transfer restarts from zero | No splice possible |
| Unknown expected size | Tolerated via content length fallback | Refused before downloading, in the engine and again in Updater | Ours stricter |
| Oversized part | Not applicable, no resume | Discarded and restarted | Ours ahead |
| Exact size before ready | Read count must equal published bytes when known | Final length must equal expected bytes exactly or the download errors; no rename otherwise | Match or stricter |
| Fingerprint before install | SHA-256 when the release published one | SHA-256 required; a feed with no fingerprint is refused before downloading | Ours stricter |
| Parse, package, signer before install | validateApk checks parse, package, signer, version, minSdk, ABI at install time | verifyUpdateFile checks parse, package, and signer after download and again at install | Match on this row's scope (the install-session minSdk and ABI question is U25, a separate row, untouched) |
| Short stream on every attempt | Single pass, incomplete check fails | Attempts exhausted, error returned, part preserved at its true length for a later resume of the same update | Ours ahead on resume, same refusal to call it ready |

One honest limit of the binding, stated so the close is
not overclaimed: the part name binds version code and
byte count, not content. Two different files published
under the same version code and the same byte count would
share a part name. That case is still closed by the gates
after the download: the finished file must match the
feed's SHA-256 fingerprint exactly, and must parse as
this app's package with this app's signer, or it is
deleted and nothing installs. A mixed file cannot be
declared ready.

## Tests that pin it

core/03-downloader/tests/engine_tests.rs, all in the
workspace gate run for this release:

- update_with_unknown_size_is_refused: size 0 errors, no
  final file.
- update_short_stream_resumes_and_completes_at_exact_size:
  a 200 with the first 100 of 250 bytes, then a 206 with
  the rest; the recorded ranges are [None, Some(100)] and
  the final file equals the full payload.
- update_short_on_every_attempt_never_completes: the part
  is preserved at 150 bytes, the call errors, no final
  file.
- update_oversized_part_is_discarded_and_restarted: 300
  seeded garbage bytes are dropped, the first request
  carries no Range, the final file equals the payload.
- update_with_wrong_final_size_errors: a short final
  length is an error.

The version-bound name and the stale-part sweep live in
the JNI wiring (download_jni.rs), which host tests cannot
drive; they are pinned by the code reading above and by
UpdateState.java constructing the identical name for its
progress read. The 0.32.0 emulator proof of the refusal
path (a right-size file with a destroyed tail refused by
the parse check, updates folder left empty) is recorded
in DRIFT-0.32.0 and stands for that surface.

## Scope notes

- The model download path (engine `download`, part name
  `{file_name}.part`) is not this row. Model files are
  named by their catalog file name, not by an update
  version, and DRIFT-0.32.0 deliberately left that path
  untouched. Nothing in this disposition changes it.
- NG34 (SHA-256 and signer check) and NG36 (update check
  cadence) are already closed rows; this file cites their
  landed behavior only where it forms part of the KG43
  comparison.
- U25 (minSdk, ABI, and signer checks inside the
  PackageInstaller session path) is a different row and
  stays OPEN, untouched by this close.

## Ledger

KG43 flips to CLOSED (0.36.108), settled by reading, no
build. Open count on this branch: 54, recomputed from
55 on the base (rows with status OPEN).

## Gates

Gate counts are recorded in the lane landing note,
scratch/0.36.108-landing-state.md, and in the draft PR
receipts comment. This release changes records only:
this file, the ledger flip, the CHANGELOG entry, and
the VERSION placeholder bump.
