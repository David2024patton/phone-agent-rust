# DRIFT 0.36.88: offline OCR, the images-as-text remainder (KG28)

## What KG28 actually was

The parity ledger row said "Offline OCR absent", but the
documents module (0.36.10) already shipped on-device OCR
for scanned PDFs and document photos. Reading the
original (data/ImageText.kt) and the landed module side
by side, the remainder was the images-as-text path:

- For a model that cannot see images, the original reads
  the text in pictures and screenshots on the phone and
  sends that text instead (setting Read text in images,
  default on, on the MODELS settings page).
- The read text for a saved image is cached beside the
  image, so a picture is never read twice.
- The assistant over other apps reads its screenshot's
  text the same way.
- The capability is named as the view_image_ocr tool in
  the original's tool list.

## What shipped

- core/33-image-text (pa-image-text), one job per file:
  config (the plain values the shell passes in), diag
  (Beacon event names and count-only diag lines;
  recognized text never rides either), block (the
  original's model-facing block wording, word for
  word, including the no-text variant), engine (the
  TextRecognizer seam), cache (the read-once cache:
  `<images>/<cache folder>/<name>.txt`, plain file
  names only, a failed read writes nothing), substitute
  (the message rewrite rule: vision model or switch off
  leaves the message alone; read images become blocks;
  unread images collapse into the one omitted note), and
  tools (the view_image_ocr contract and runner).
- Settings in core/01-config: image_text_enabled
  (default true, the original's default),
  image_text_max_edge (2400, the original's MAX_EDGE),
  image_text_cache_dir_name ("text", the original's
  layout).
- app-core image_text_jni: the settings read and save
  wires, the one-image read wire (cache first, the
  documents OCR engine on a miss), and the
  view_image_ocr tool wire. The recognizer seam is
  wired to pa-documents' ocr_image here, with the same
  models dir and the same stage-folder rule the
  documents wires use.
- Java: Core natives; ImageText (the shell helper);
  ChatEngine's media path: when the loaded model cannot
  see photos, any audio riding along is covered, and
  the switch is on, the photos are read on the phone
  and the message goes out as substituted text through
  the ordinary text path instead of being refused; and
  ImageTextActivity, the Read text in images surface
  under Settings (switch, OCR models state, and the
  read proof: a path field, a Read button showing the
  exact block a model would get, and a view_image_ocr
  tool button).

## Deliberate differences

- The recognition ENGINE differs from the original on
  purpose. The original bundles ML Kit's Latin
  recognizer. Ours reuses the one OCR engine the roster
  already ships, sceptre in core/27-documents, per the
  one engine per job law: no second engine, no ML Kit
  dependency, and no cloud OCR road anywhere. Both are
  fully on-device and offline; the wording, cache, and
  substitution behavior match the original.
- The original applies the substitution inside its
  agent engine on every send path (user messages, tool
  results carrying images, context hygiene). Ours wires
  the one send path that exists for images today:
  ChatEngine's media path, which is also the path that
  used to refuse these messages outright. Tool results
  in our agent loop do not carry images yet, and our
  compaction does not strip images, so there is no
  second call site to wire; the substitute rule itself
  is built and tested in the crate for the day one
  appears.
- The original's assistant screenshot read rides the
  floating assistant panel, which is KG29 and still a
  slot. The read function the panel will call is built
  (the same read wire the surface proves); wiring it
  into the panel lands with the panel.

## Already covered by the landed documents module

- Scanned PDF recognition and document photo OCR
  (0.36.10) are the same engine this release reuses;
  they were not rebuilt. PDF pages do not go through
  the image text cache: a document import is a one-time
  extraction, not a chat picture that recurs.

## Proof

- Server release build (serialized under the gate
  discipline, CARGO_BUILD_JOBS=2): APK 142,117,200
  bytes, under the 146,800,640 cap; sha256
  3a9576f3591dff6d37207216077215f47a06c0ece0775203f701
  51d4015a5092; signer SHA-256 175b1863... unchanged
  (apksigner verify, CN=AlphaAide); aapt2 badging
  versionCode 131, versionName 0.36.88; 8 native
  libraries; readelf sweep clean (every NEEDED a
  sibling library or libm/libdl/libc); strings sweep
  zero hits for AndroidHarness and Sanuu7 on all 8.
- Emulator (harness88, port 6144, verified free before
  use): the APK installed clean and dumpsys package
  reports versionCode=131, versionName=0.36.88. A
  fixture image with known text ("Workshop notes /
  The door code is 4815.") was pushed to the device.
  The recognition run itself is PHONE-PROOF: the app
  surface stayed in the system "isn't responding"
  dialog on this rig under the day's sibling load
  (server load over 100 with many lanes' emulators
  and builds running), across two attempts, so the
  Read text in images screen could not be driven.
  Per the lane's standing instruction this is recorded
  as PHONE-PROOF with the exact end-test steps below
  instead of blocking. Note also the 0.36.10 finding:
  on this emulator the sceptre engine's recognition
  returns no text under ARM translation even when the
  surface responds, so an emulator read would not have
  settled recognition either way.

## The phone proof that stays open

Recognition on David's real ARM phone is the closing
proof for the whole OCR family and it does NOT close
here: it was opened by 0.36.10 for the documents module
and it covers this release's reads too, because both
run the same engine. It stays PHONE-PROOF. On the
phone, the end test is: open Settings, then Read text
in images; confirm the switch is on and the models
state says the OCR models are on the phone; name a
photo of a sign or a page in the path field and tap
Read this image; the block should show the words from
the photo. Then send that photo in a chat on a model
that cannot see images: the reply should use the words
from the photo instead of refusing.

## Gates

Local, gate of record: cargo test --workspace exit 0,
1719 passed / 0 failed / 114 suites (pa-image-text 19,
pa-config 77 including the new image_text defaults
test, pa-android-core green with the new wires);
clippy --workspace --all-targets exit 0; fmt --check
exit 0; full-tree javac exit 0, 396 classes, 8
pre-existing warnings. Logs: scratch/test-0.36.88.log,
scratch/clippy-0.36.88.log, scratch/javac-0.36.88.log.
One local test run died mid-build on a disk quota
error from the shared VM disk (many sibling lanes'
target dirs); the rerun finished green with no code
change. No em dashes in the new prose.
